import { describe, expect, it } from "vitest";
import { type Content, describe as say, emptyContent, encode, locationProblem, looksLikeLink, slug } from "./content";

const c = (patch: Partial<Content>): Content => ({ ...emptyContent, ...patch });

describe("link", () => {
  it("keeps a URL with a scheme as typed", () => {
    expect(encode(c({ link: "https://example.com/a?b=1" }))).toBe("https://example.com/a?b=1");
    expect(encode(c({ link: "  http://x.io  " }))).toBe("http://x.io");
  });
  it("adds https:// to a bare domain", () => {
    expect(encode(c({ link: "shop.com/menu" }))).toBe("https://shop.com/menu");
    expect(encode(c({ link: "café.fr" }))).toBe("https://café.fr");
  });
  it("is null when empty", () => expect(encode(c({ link: "   " }))).toBeNull());
  it("recognises links and non-links", () => {
    expect(looksLikeLink("example.com")).toBe(true);
    expect(looksLikeLink("mailto:a@b.c")).toBe(true);
    expect(looksLikeLink("hello world")).toBe(false);
    expect(looksLikeLink("just-a-word")).toBe(false);
  });
});

describe("wifi", () => {
  const wifi = (w: Partial<Content["wifi"]>) =>
    encode(c({ type: "wifi", wifi: { ...emptyContent.wifi, ...w } }));
  it("writes the standard Wi-Fi format", () => {
    expect(wifi({ ssid: "Home", password: "secret" })).toBe("WIFI:T:WPA;S:Home;P:secret;H:false;;");
  });
  it("escapes the reserved characters in name and password", () => {
    expect(wifi({ ssid: 'a;b,c:d"e\\f', password: "p;w" })).toBe(
      'WIFI:T:WPA;S:a\\;b\\,c\\:d\\"e\\\\f;P:p\\;w;H:false;;',
    );
  });
  it("omits the password for an open network and marks hidden ones", () => {
    expect(wifi({ ssid: "Cafe", password: "ignored", security: "nopass", hidden: true })).toBe(
      "WIFI:T:nopass;S:Cafe;H:true;;",
    );
  });
  it("needs a network name", () => expect(wifi({ ssid: "", password: "x" })).toBeNull());
});

describe("contact", () => {
  const card = (k: Partial<Content["contact"]>) =>
    encode(c({ type: "contact", contact: { ...emptyContent.contact, ...k } }));
  it("writes a vCard 3.0 with CRLF line endings, omitting empty fields", () => {
    expect(card({ name: "Ada Lovelace", phone: "+44 20 1234", email: "ada@x.org" })).toBe(
      [
        "BEGIN:VCARD",
        "VERSION:3.0",
        "N:Lovelace;Ada;;;",
        "FN:Ada Lovelace",
        "TEL:+44 20 1234",
        "EMAIL:ada@x.org",
        "END:VCARD",
      ].join("\r\n"),
    );
  });
  it("escapes commas, semicolons and backslashes", () => {
    expect(card({ name: "Cher", org: "A, B; C\\D" })).toContain("ORG:A\\, B\\; C\\\\D");
    expect(card({ name: "Cher" })).toContain("N:;Cher;;;");
  });
  it("needs a name", () => expect(card({ phone: "1" })).toBeNull());
});

describe("email and phone", () => {
  it("writes a mailto link with encoded parts", () => {
    const e = (m: Partial<Content["email"]>) =>
      encode(c({ type: "email", email: { ...emptyContent.email, ...m } }));
    expect(e({ to: "a@b.co" })).toBe("mailto:a@b.co");
    expect(e({ to: "a@b.co", subject: "Hi there", body: "1 & 2" })).toBe(
      "mailto:a@b.co?subject=Hi%20there&body=1%20%26%202",
    );
    expect(e({ to: "", subject: "x" })).toBeNull();
  });
  it("writes a tel link without spaces", () => {
    expect(encode(c({ type: "phone", phone: "+33 6 12 34 56 78" }))).toBe("tel:+33612345678");
    expect(encode(c({ type: "phone", phone: " " }))).toBeNull();
  });
});

describe("location", () => {
  const geo = (location: string) => encode(c({ type: "location", location }));
  it("writes a geo: URI from latitude, longitude as maps apps copy it", () => {
    expect(geo("48.8584, 2.2945")).toBe("geo:48.8584,2.2945");
    expect(geo(" -33.8568 151.2153 ")).toBe("geo:-33.8568,151.2153");
    expect(geo("48.8584° N, 2.2945° E")).toBe("geo:48.8584,2.2945");
    expect(geo("40.6892° S, 74.0445° W")).toBe("geo:-40.6892,-74.0445");
  });
  it("makes no code from anything else, or from a point off the Earth", () => {
    expect(geo("")).toBeNull();
    expect(geo("Eiffel Tower")).toBeNull();
    expect(geo("48.8584")).toBeNull();
    expect(geo("48,8584 2,2945")).toBeNull();
    expect(geo("91, 2")).toBeNull();
    expect(geo("48, 181")).toBeNull();
  });
  it("hints at the format only once the value can't become one", () => {
    expect(locationProblem("")).toBeNull();
    expect(locationProblem("48.8")).toBeNull();
    expect(locationProblem("48.8584, ")).toBeNull();
    expect(locationProblem("48.8584° N, 2")).toBeNull();
    expect(locationProblem("-90, 180")).toBeNull();
    expect(locationProblem("Eiffel Tower")).toMatch(/latitude and longitude/);
    expect(locationProblem("48,8584 2,2945")).toMatch(/latitude and longitude/);
    expect(locationProblem("95, 10")).toMatch(/-90 to 90/);
  });
});

describe("text and slug", () => {
  it("keeps text as typed", () => expect(encode(c({ type: "text", text: "Hi\nthere" }))).toBe("Hi\nthere"));
  it("makes file-name-safe slugs", () => {
    expect(slug(c({ link: "https://www.Example.com/a" }))).toBe("www-example-com");
    expect(slug(c({ type: "wifi", wifi: { ...emptyContent.wifi, ssid: "Café 2" } }))).toBe("wifi-cafe-2");
    expect(slug(c({ link: "" }))).toBe("code");
  });
});

describe("description", () => {
  it("names the Wi-Fi network but never its password", () => {
    const d = say(c({ type: "wifi", wifi: { ...emptyContent.wifi, ssid: "Home", password: "secret" } }));
    expect(d).toBe("QR code to join the Wi-Fi network Home");
    expect(d).not.toContain("secret");
  });
  it("shows a completed link", () => expect(say(c({ link: "shop.com" }))).toBe("QR code for https://shop.com"));
});
