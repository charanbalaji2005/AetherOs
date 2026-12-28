import { notFound } from "next/navigation";
import { DocsPage } from "@/components/pages/docs";
import docs from "@/data/docs.json";

type Props = { params: Promise<{ slug?: string[] }> };
const find = async (p: Props["params"]) => { const s = ((await p).slug ?? []).join("/"); return docs.find((d) => d.slug === s); };
export const dynamicParams = false;
export const generateStaticParams = () => docs.map((d) => ({ slug: d.slug ? [d.slug] : [] }));
export async function generateMetadata({ params }: Props) { const d = await find(params); return { title: d?.title, description: d?.summary }; }
export default async function Page({ params }: Props) { const d = await find(params); if (!d) notFound(); return <DocsPage doc={d} />; }
