// What goes into the code: each content type's fields and the text phone
// cameras understand for it (design: "Content types").

export type ContentType = "link" | "text" | "wifi" | "contact" | "email" | "phone";
export type Security = "WPA" | "WEP" | "nopass";

export type Content = {
  type: ContentType;
  link: string;
  text: string;
  wifi: { ssid: string; password: string; security: Security; hidden: boolean };
  contact: { name: string; phone: string; email: string; org: string; url: string };
  email: { to: string; subject: string; body: string };
  phone: string;
};

export const emptyContent: Content = {
  type: "link",
  link: "",
  text: "",
  wifi: { ssid: "", password: "", security: "WPA", hidden: false },
  contact: { name: "", phone: "", email: "", org: "", url: "" },
  email: { to: "", subject: "", body: "" },
  phone: "",
};

export const typeLabels: Record<ContentType, string> = {
  link: "Link",
  text: "Text",
  wifi: "Wi-Fi",
  contact: "Contact",
  email: "Email",
  phone: "Phone",
};

/** Types that need more than the landing bar's one field. */
export const multiField = (t: ContentType) => t === "wifi" || t === "contact" || t === "email";

const scheme = /^[a-z][a-z0-9+.-]*:/i;
const domain = /^[^\s/@]+\.[a-z]{2,}(?::\d+)?(?:[/?#]\S*)?$/i;

/** A link as people type it: with a scheme, or a bare domain like "shop.com/menu". */
export function looksLikeLink(v: string): boolean {
  const s = v.trim();
  return !/\s/.test(s) && (scheme.test(s) || domain.test(s));
}

/** Backslash before the characters the Wi-Fi format reserves. */
const wifiEscape = (s: string) => s.replace(/([\\;,:"])/g, "\\$1");
/** vCard 3.0 text value escaping. */
const vcardEscape = (s: string) =>
  s.replace(/\\/g, "\\\\").replace(/([,;])/g, "\\$1").replace(/\r?\n/g, "\\n");

/** The text to encode, or null while a required field is empty. */
export function encode(c: Content): string | null {
  switch (c.type) {
    case "link": {
      const v = c.link.trim();
      if (!v) return null;
      return !scheme.test(v) && domain.test(v) ? `https://${v}` : v;
    }
    case "text":
      return c.text.trim() ? c.text : null;
    case "wifi": {
      const { ssid, password, security, hidden } = c.wifi;
      if (!ssid) return null;
      const pass = security === "nopass" ? "" : `P:${wifiEscape(password)};`;
      return `WIFI:T:${security};S:${wifiEscape(ssid)};${pass}H:${hidden};;`;
    }
    case "contact": {
      const { name, phone, email, org, url } = c.contact;
      const full = name.trim();
      if (!full) return null;
      const parts = full.split(/\s+/);
      const family = parts.length > 1 ? parts.pop()! : "";
      const lines = [
        "BEGIN:VCARD",
        "VERSION:3.0",
        `N:${vcardEscape(family)};${vcardEscape(parts.join(" "))};;;`,
        `FN:${vcardEscape(full)}`,
        org.trim() && `ORG:${vcardEscape(org.trim())}`,
        phone.trim() && `TEL:${vcardEscape(phone.trim())}`,
        email.trim() && `EMAIL:${vcardEscape(email.trim())}`,
        url.trim() && `URL:${vcardEscape(url.trim())}`,
        "END:VCARD",
      ];
      return lines.filter(Boolean).join("\r\n");
    }
    case "email": {
      const to = c.email.to.trim();
      if (!to) return null;
      const q = [
        c.email.subject && `subject=${encodeURIComponent(c.email.subject)}`,
        c.email.body && `body=${encodeURIComponent(c.email.body)}`,
      ].filter(Boolean);
      return `mailto:${to}${q.length ? `?${q.join("&")}` : ""}`;
    }
    case "phone": {
      const n = c.phone.replace(/\s+/g, "");
      return n ? `tel:${n}` : null;
    }
  }
}

/** A short, file-name-safe description of the content, for download names. */
export function slug(c: Content): string {
  const raw =
    c.type === "link"
      ? c.link.replace(scheme, "").replace(/^\/\//, "").split(/[/?#]/)[0]
      : c.type === "wifi"
        ? `wifi-${c.wifi.ssid}`
        : c.type === "contact"
          ? c.contact.name
          : c.type === "email"
            ? c.email.to.split("@")[0]
            : c.type === "phone"
              ? "phone"
              : c.text.split(/\s+/).slice(0, 4).join(" ");
  const s = raw
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 40);
  return s || "code";
}

/** What the code does, in words, for screen readers (never the Wi-Fi password). */
export function describe(c: Content): string {
  switch (c.type) {
    case "link":
      return `QR code for ${encode(c) ?? "a link"}`;
    case "text":
      return `QR code with the text: ${c.text.slice(0, 80)}`;
    case "wifi":
      return `QR code to join the Wi-Fi network ${c.wifi.ssid}`;
    case "contact":
      return `QR code with the contact card of ${c.contact.name}`;
    case "email":
      return `QR code to email ${c.email.to}`;
    case "phone":
      return `QR code to call ${c.phone}`;
  }
}
