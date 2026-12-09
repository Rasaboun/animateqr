import type { ReactNode } from "react";
import { Button } from "@astryxdesign/core/Button";
import { CodeBlock } from "@astryxdesign/core/CodeBlock";
import { Dialog, DialogHeader } from "@astryxdesign/core/Dialog";
import { Collapsible, CollapsibleGroup } from "@astryxdesign/core/Collapsible";
import { Heading } from "@astryxdesign/core/Heading";
import { Text } from "@astryxdesign/core/Text";

const repo = "https://github.com/Rasaboun/animateqr";

// GitHub's mark, from Primer Octicons (MIT, (c) GitHub Inc.)
function GitHubMark() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden className="glyph">
      <path fill="currentColor" d="M6.766 11.328c-2.063-.25-3.516-1.734-3.516-3.656 0-.781.281-1.625.75-2.188-.203-.515-.172-1.609.063-2.062.625-.078 1.468.25 1.968.703.594-.187 1.219-.281 1.985-.281.765 0 1.39.094 1.953.265.484-.437 1.344-.765 1.969-.687.218.422.25 1.515.046 2.047.5.593.766 1.39.766 2.203 0 1.922-1.453 3.375-3.547 3.64.531.344.89 1.094.89 1.954v1.625c0 .468.391.734.86.547C13.781 14.359 16 11.53 16 8.03 16 3.61 12.406 0 7.984 0 3.563 0 0 3.61 0 8.031a7.88 7.88 0 0 0 5.172 7.422c.422.156.828-.125.828-.547v-1.25c-.219.094-.5.156-.75.156-1.031 0-1.64-.562-2.078-1.609-.172-.422-.36-.672-.719-.719-.187-.015-.25-.093-.25-.187 0-.188.313-.328.625-.328.453 0 .844.281 1.25.86.313.452.64.655 1.031.655s.641-.14 1-.5c.266-.265.47-.5.657-.656" />
    </svg>
  );
}

/** The library's source, from the top bar. */
export function GitHubLink() {
  return <Button label="AnimateQR on GitHub" isIconOnly variant="ghost" size="sm" href={repo} target="_blank" rel="noreferrer" icon={<GitHubMark />} />;
}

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

// JavaScript (browsers, workers, Node), Rust, and the command line
const install = `npm install animateqr
cargo add animateqr
cargo install animateqr-cli`;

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
        <section className="about-library" aria-labelledby="about-library">
          <Heading level={3} id="about-library">
            The library
          </Heading>
          <Text as="p">
            The codes come from animateqr, an open-source library: one Rust core that gives the same code on every platform. This page runs it in your browser, as
            WebAssembly. It is free to use under MIT or Apache-2.0, whichever you prefer.
          </Text>
          <CodeBlock code={install} language="bash" title="Install" hasLanguageLabel={false} size="sm" width="100%" />
          <Text as="p" type="supporting" color="secondary">
            For Swift (iOS, macOS), add the GitHub URL as a package in Xcode. For Kotlin (Android), download the AAR from a GitHub release.
          </Text>
          <Button label="View on GitHub" href={repo} target="_blank" rel="noreferrer" icon={<GitHubMark />} />
        </section>
        <Text type="supporting" color="secondary">
          Emoji adapted from{" "}
          <a href="https://googlefonts.github.io/noto-emoji-files/" target="_blank" rel="noreferrer">
            Noto Emoji
          </a>{" "}
          by Google,{" "}
          <a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">
            CC BY 4.0
          </a>
          .{" "}
          <a href="/licenses.txt" target="_blank" rel="noreferrer">
            Licences
          </a>{" "}
          of the other code and fonts this page includes.
        </Text>
      </div>
    </Dialog>
  );
}
