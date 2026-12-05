import "./globals.css";
import type { Metadata } from "next";
import { ToastProvider } from "@/components/ui";

export const metadata: Metadata = { title: "Wigmore Doc", description: "Proposals, quotes, contracts and e-signatures — by Huhbyte AI" };

const themeScript = `try{var t=localStorage.getItem('wd-theme');if(t)document.documentElement.dataset.theme=t}catch(e){}`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return <html lang="en" suppressHydrationWarning><head><script dangerouslySetInnerHTML={{ __html: themeScript }} /><style>{`@keyframes spin{to{transform:rotate(360deg)}}`}</style></head><body><ToastProvider>{children}</ToastProvider></body></html>;
}
