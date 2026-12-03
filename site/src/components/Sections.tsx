import type { ReactNode } from "react";
import { Dialog, DialogHeader } from "@astryxdesign/core/Dialog";
import { Collapsible, CollapsibleGroup } from "@astryxdesign/core/Collapsible";
import { Text } from "@astryxdesign/core/Text";

export function Mark({ size = 22 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden className="mark">
      <rect x="1" y="1" width="22" height="22" rx="6" fill="currentColor" />
      <g fill="none" stroke="var(--mark-ink)" strokeWidth="1.6">
        <rect x="5" y="5" width="5" height="5" rx="1.2" />
        <rect x="14" y="5" width="5" height="5" rx="1.2" />
        <rect x="5" y="14" width="5" height="5" rx="1.2" />
      </g>
      <g fill="var(--mark-ink)">
        <rect x="14" y="14" width="2" height="2" rx=".5" />
        <rect x="17" y="17" width="2" height="2" rx=".5" />
        <rect x="17" y="14" width="2" height="2" rx=".5" opacity=".55" />
      </g>
    </svg>
  );
}

/** The bar across the top: the name, and whatever the page needs on the right. */
export function TopBar({ children }: { children: ReactNode }) {
  return (
    <header className="topbar">
      <a href="/" className="wordmark" aria-label="AnimateQR home">
        <Mark /> <span className="wordmark-text">AnimateQR</span>
      </a>
      <div className="topbar-end">{children}</div>
    </header>
  );
}

const steps = [
  "Type a link, or some text, a Wi-Fi network, a contact, an email or a phone number.",
  "Add a picture, a GIF or a video. Its colours become the dots of the code, and a GIF or a video makes a code that moves.",
  "Download it. Each code is read back first, by the same decoder that made it, so you know it scans.",
];

const faq = [
  { q: "Is my picture uploaded?", a: "No. Everything happens in your browser: the code is made and checked on this device, and nothing is sent anywhere." },
  {
    q: "Will it scan when printed small?",
    a: "Choose the Large size for print and keep the code at least 2 cm wide. Bigger dots (More options) scan from further away.",
  },
  { q: "Do animated codes scan?", a: "Yes. Every frame is a complete code, so a phone can read it at any moment. The first frame is checked before you download." },
  { q: "Is it free?", a: "Yes." },
];

/** How it works and the common questions, out of the way until asked for. */
export function About({ isOpen, onOpenChange }: { isOpen: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Dialog isOpen={isOpen} onOpenChange={onOpenChange} width={520}>
      <DialogHeader title="About AnimateQR" onOpenChange={onOpenChange} />
      <div className="about">
        <ol className="about-steps">
          {steps.map((st) => (
            <li key={st}>
              <Text>{st}</Text>
            </li>
          ))}
        </ol>
        <CollapsibleGroup hasDividers>
          {faq.map((f) => (
            <Collapsible key={f.q} value={f.q} trigger={<Text weight="medium">{f.q}</Text>}>
              <Text color="secondary" as="p">
                {f.a}
              </Text>
            </Collapsible>
          ))}
        </CollapsibleGroup>
        <Text type="supporting" color="secondary">
          Made with the animateqr library, MIT or Apache-2.0. Emoji adapted from{" "}
          <a href="https://googlefonts.github.io/noto-emoji-files/" target="_blank" rel="noreferrer">
            Noto Emoji
          </a>{" "}
          by Google,{" "}
          <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">
            CC BY 4.0
          </a>
          .
        </Text>
      </div>
    </Dialog>
  );
}
