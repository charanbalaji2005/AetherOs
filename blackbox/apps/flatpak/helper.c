// SPDX-License-Identifier: GPL-3.0-or-later
// Does the Flatpak work of the BlackBox Store in a process of its own, which can be stopped at any time.
// Lines on standard output, fields separated by tabs:
//   progress <0-100> <text>     installed <ref> <version> <size> <has update> <name> <origin>
//   detail <key> <value>        error <text>
#include <flatpak.h>
#include <locale.h>
#include <stdio.h>
#include <string.h>

static int fail(GError *e) {
    g_autofree char *m = g_strdup(e ? e->message : "unknown error"); g_strdelimit(m, "\n\t", ' ');
    g_print("error\t%s\n", m); return 1;
}
static const char *or(const char *a, const char *b) { return a && *a ? a : b; }

typedef struct { guint done, total; char *what; } Run;

static void changed(FlatpakTransactionProgress *p, Run *r) {
    int all = r->total ? (int)((r->done * 100 + flatpak_transaction_progress_get_progress(p)) / r->total) : 0;
    g_autofree char *s = flatpak_transaction_progress_get_status(p); g_strdelimit(s, "\n\t", ' ');
    g_print("progress\t%d\t%s%s\n", MIN(all, 100), or(r->what, ""), s);
}
static void started(FlatpakTransaction *t, FlatpakTransactionOperation *op, FlatpakTransactionProgress *p, Run *r) {
    (void)t; g_autoptr(FlatpakRef) f = flatpak_ref_parse(flatpak_transaction_operation_get_ref(op), NULL);
    g_free(r->what); r->what = g_strdup(f && flatpak_ref_get_kind(f) == FLATPAK_REF_KIND_RUNTIME ? "Shared part: " : "");
    flatpak_transaction_progress_set_update_frequency(p, 400);
    g_signal_connect(p, "changed", G_CALLBACK(changed), r); changed(p, r);
}
static void finished(FlatpakTransaction *t, FlatpakTransactionOperation *op, const char *commit, int result, Run *r) { (void)t; (void)op; (void)commit; (void)result; r->done++; }
static gboolean ready(FlatpakTransaction *t, Run *r) { GList *l = flatpak_transaction_get_operations(t); r->total = g_list_length(l); g_list_free_full(l, g_object_unref); return TRUE; }
static gboolean op_error(FlatpakTransaction *t, FlatpakTransactionOperation *op, const GError *e, int details, Run *r) {
    (void)t; (void)op; (void)r; (void)e; return details & FLATPAK_TRANSACTION_ERROR_DETAILS_NON_FATAL;  // languages and themes may fail
}

static int transaction(FlatpakInstallation *i, const char *verb, char **refs) {
    GError *e = NULL; Run r = { 0 }; g_autoptr(FlatpakTransaction) t = flatpak_transaction_new_for_installation(i, NULL, &e); if (!t) return fail(e);
    flatpak_transaction_add_default_dependency_sources(t);
    if (!strcmp(verb, "remove")) flatpak_transaction_set_disable_prune(t, FALSE);
    int added = 0;
    if (!strcmp(verb, "update") && !*refs) {
        g_autoptr(GPtrArray) u = flatpak_installation_list_installed_refs_for_update(i, NULL, &e); if (!u) return fail(e);
        for (guint k = 0; k < u->len; k++) { g_autofree char *s = flatpak_ref_format_ref(FLATPAK_REF(u->pdata[k])); if (flatpak_transaction_add_update(t, s, NULL, NULL, NULL)) added++; }
    }
    for (; *refs; refs++) {
        gboolean ok = !strcmp(verb, "install") ? flatpak_transaction_add_install(t, "flathub", *refs, NULL, &e) : !strcmp(verb, "remove") ? flatpak_transaction_add_uninstall(t, *refs, &e) : flatpak_transaction_add_update(t, *refs, NULL, NULL, &e);
        if (!ok) return fail(e);
        added++;
    }
    if (!added) return 0;
    g_signal_connect(t, "ready", G_CALLBACK(ready), &r); g_signal_connect(t, "new-operation", G_CALLBACK(started), &r);
    g_signal_connect(t, "operation-done", G_CALLBACK(finished), &r); g_signal_connect(t, "operation-error", G_CALLBACK(op_error), &r);
    return flatpak_transaction_run(t, NULL, &e) ? 0 : fail(e);
}

static int list(FlatpakInstallation *i) {
    GError *e = NULL; g_autoptr(GHashTable) updates = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, NULL);
    g_autoptr(GPtrArray) u = flatpak_installation_list_installed_refs_for_update(i, NULL, NULL);  // needs the internet: without it there are just none
    for (guint k = 0; u && k < u->len; k++) g_hash_table_add(updates, flatpak_ref_format_ref(FLATPAK_REF(u->pdata[k])));
    g_autoptr(GPtrArray) a = flatpak_installation_list_installed_refs(i, NULL, &e); if (!a) return fail(e);
    for (guint k = 0; k < a->len; k++) {
        FlatpakInstalledRef *r = a->pdata[k]; g_autofree char *ref = flatpak_ref_format_ref(FLATPAK_REF(r)); gboolean app = flatpak_ref_get_kind(FLATPAK_REF(r)) == FLATPAK_REF_KIND_APP, up = g_hash_table_contains(updates, ref);
        if (!app && !up) continue;
        g_print("installed\t%s\t%s\t%" G_GUINT64_FORMAT "\t%d\t%s\t%s\n", ref, or(flatpak_installed_ref_get_appdata_version(r), ""), flatpak_installed_ref_get_installed_size(r), up,
            or(flatpak_installed_ref_get_appdata_name(r), flatpak_ref_get_name(FLATPAK_REF(r))), or(flatpak_installed_ref_get_origin(r), ""));
    }
    return 0;
}

static void permissions(GBytes *meta) {  // what the application may do, as "detail permission <group>=<value>"
    g_autoptr(GKeyFile) k = g_key_file_new(); if (!meta || !g_key_file_load_from_bytes(k, meta, G_KEY_FILE_NONE, NULL)) return;
    const char *groups[] = { "Context", "Session Bus Policy", "System Bus Policy" };
    for (int g = 0; g < 3; g++) {
        g_auto(GStrv) keys = g_key_file_get_keys(k, groups[g], NULL, NULL);
        for (char **x = keys; x && *x; x++) { g_autofree char *v = g_key_file_get_string(k, groups[g], *x, NULL); g_print("detail\tpermission\t%s=%s\n", g ? groups[g] : *x, g ? *x : v); }
    }
}
static int info(FlatpakInstallation *i, const char *ref) {
    GError *e = NULL; g_autoptr(FlatpakRef) f = flatpak_ref_parse(ref, &e); if (!f) return fail(e);
    g_autoptr(FlatpakInstalledRef) have = flatpak_installation_get_installed_ref(i, flatpak_ref_get_kind(f), flatpak_ref_get_name(f), flatpak_ref_get_arch(f), flatpak_ref_get_branch(f), NULL, NULL);
    if (have) { g_print("detail\tinstalled\t%" G_GUINT64_FORMAT "\n", flatpak_installed_ref_get_installed_size(have)); g_autoptr(GBytes) m = flatpak_installed_ref_load_metadata(have, NULL, NULL); permissions(m); return 0; }
    g_autoptr(FlatpakRemoteRef) r = flatpak_installation_fetch_remote_ref_sync(i, "flathub", flatpak_ref_get_kind(f), flatpak_ref_get_name(f), flatpak_ref_get_arch(f), flatpak_ref_get_branch(f), NULL, &e); if (!r) return fail(e);
    g_print("detail\tdownload\t%" G_GUINT64_FORMAT "\ndetail\tsize\t%" G_GUINT64_FORMAT "\n", flatpak_remote_ref_get_download_size(r), flatpak_remote_ref_get_installed_size(r));
    permissions(flatpak_remote_ref_get_metadata(r)); return 0;
}
static void catalogue_progress(const char *status, guint p, gboolean estimating, gpointer d) { (void)estimating; (void)d; g_autofree char *s = g_strdup(status); g_strdelimit(s, "\n\t", ' '); g_print("progress\t%u\t%s\n", p, s); }

int main(int argc, char **argv) {
    setlocale(LC_ALL, ""); setvbuf(stdout, NULL, _IOLBF, 0);
    if (argc < 2) return g_printerr("usage: list | info <ref> | install|remove|update [ref...] | catalogue\n"), 2;
    GError *e = NULL; g_autoptr(FlatpakInstallation) i = flatpak_installation_new_system(NULL, &e); if (!i) return fail(e);
    if (!strcmp(argv[1], "list")) return list(i);
    if (!strcmp(argv[1], "info") && argc == 3) return info(i, argv[2]);
    if (!strcmp(argv[1], "catalogue")) return flatpak_installation_update_appstream_full_sync(i, "flathub", NULL, catalogue_progress, NULL, NULL, NULL, &e) ? 0 : fail(e);
    if (!strcmp(argv[1], "install") || !strcmp(argv[1], "remove") || !strcmp(argv[1], "update")) return transaction(i, argv[1], argv + 2);
    return 2;
}
