import { useEffect } from "react";
import { createRoot } from "react-dom/client";
import "@/app/globals.css";
import { DocsPage } from "@/components/pages/docs";
import { DownloadPage } from "@/components/pages/download";
import { Home } from "@/components/pages/home";
import { InstallPage } from "@/components/pages/install";
import * as Product from "@/components/pages/product";
import * as Project from "@/components/pages/project";
import { CommandMenu } from "@/components/site/command";
import { Footer } from "@/components/site/footer";
import { Header } from "@/components/site/header";
import docs from "@/data/docs.json";
import { usePathname } from "./router";

const pages: Record<string, () => React.ReactNode> = {
  "/": Home, "/download": DownloadPage, "/install": InstallPage, "/features": Product.FeaturesPage, "/packages": Product.PackagesPage, "/hardware": Product.HardwarePage, "/performance": Product.PerformancePage, "/security": Product.SecurityPage,
  "/releases": Project.ReleasesPage, "/changelog": Project.ChangelogPage, "/developers": Project.DevelopersPage, "/roadmap": Project.RoadmapPage, "/community": Project.CommunityPage, "/support": Project.SupportPage, "/about": Project.AboutPage, "/status": Project.StatusPage,
};
function App() {
  const path = usePathname(), Page = pages[path], doc = docs.find((d) => path === (d.slug ? `/docs/${d.slug}` : "/docs"));
  useEffect(() => { document.querySelector("main")?.focus({ preventScroll: true }); }, [path]);
  return <><Header /><main id="main" tabIndex={-1} key={path} className="outline-none">{doc ? <DocsPage doc={doc} /> : Page ? <Page /> : <Project.NotFoundPage />}</main><Footer /><CommandMenu /></>;
}
createRoot(document.getElementById("root")!).render(<App />);
