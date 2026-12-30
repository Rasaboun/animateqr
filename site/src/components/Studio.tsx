import { type ClipboardEvent, type FocusEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { AnimatePresence, motion, useReducedMotion } from "motion/react";
import { Button } from "@astryxdesign/core/Button";
import { ButtonGroup } from "@astryxdesign/core/ButtonGroup";
import { DropdownMenu, DropdownMenuDivider, DropdownMenuGroup, DropdownMenuItem, DropdownMenuRadioGroup, DropdownMenuRadioItem } from "@astryxdesign/core/DropdownMenu";
import { Icon } from "@astryxdesign/core/Icon";
import { Popover } from "@astryxdesign/core/Popover";
import { ProgressBar } from "@astryxdesign/core/ProgressBar";
import { Spinner } from "@astryxdesign/core/Spinner";
import { Text } from "@astryxdesign/core/Text";
import { TextArea } from "@astryxdesign/core/TextArea";
import { TextInput } from "@astryxdesign/core/TextInput";
import { useKeyboardUp } from "../lib/keyboard";
import { type Content, type Security, describe, locationProblem } from "../lib/content";
import type { Media } from "../lib/media";
import { type Ec, type Format, type Look, type ScanResult, type Settings, type Size, downloadFormat, effectiveDots, effectiveSize, fileSize, gifBudget, isBlended, isClear, isLightCode, presets, scanStatus, shadeFix, sizeLabel, sizePx } from "../lib/settings";
import { ContentChip, Segmented, Slider, Toggle, fold, spring, swap, unfold, unfoldReduced } from "./Controls";
import { PhotoPlus } from "./Landing";
import { QrImage } from "./QrImage";

export type Shown = {
  url: string;
  bytes: Uint8Array;
  report: ScanResult;
  modulePx: number;
  side: number;
  kind: "still" | "gif";
  wave: boolean;
};
export type GifState = { phase: "idle" | "waiting" | "building" | "fitting" | "ready" | "error"; done: number; total: number };
export type Fix = "dots" | "contrast" | "ec" | "shade" | "solid" | "logo";

type Props = {
  content: Content;
  setContent: (c: Content) => void;
  text: string | null;
  settings: Settings;
  set: (patch: Partial<Settings>) => void;
  media: Media | null;
  onPick: () => void;
  onRemoveMedia: () => void;
  onPaste: (e: ClipboardEvent<HTMLElement>) => void;
  shown: Shown | null;
  checking: boolean;
  error: string | null;
  gif: GifState;
  onCancelGif: () => void;
  originalSize?: number;
  onToggleFit: () => void;
  onDownload: () => void;
  onCopy: () => Promise<boolean>;
  onFix: (fix: Fix) => void;
  dragging: boolean;
  busy: boolean;
};


const placeholders: Record<Content["type"], string> = {
  link: "Type a link to see your code",
  text: "Type some text to see your code",
  wifi: "Add the network name to see your code",
  contact: "Add a name to see your code",
  email: "Add an email address to see your code",
  phone: "Add a phone number to see your code",
  location: "Add a latitude and longitude, like 48.8584, 2.2945, to see your code",
};

const isAnimated = (p: Props) => p.settings.look === "animated" && !!p.media && p.media.kind !== "image";

/** The code, centre stage, with its scan check underneath. */
export function Stage(p: Props) {
  const s = p.shown;
  const building = isAnimated(p) && (p.gif.phase === "building" || p.gif.phase === "waiting");
  const verifying = p.gif.total > 0 && p.gif.done === p.gif.total;
  const previewFailed = building && !p.checking && s?.kind === "still" && !s.report.passed;
  const canFit = s?.kind === "gif" && (p.originalSize !== undefined || s.bytes.length >= gifBudget);
  return (
    <div className="stage-code" data-animated={isAnimated(p) || undefined}>
      {/* a clear code sits on a checkerboard: light under a dark code, dark under a light one */}
      <div className="sheet" data-bare={p.settings.quietZone < 2 || undefined} data-clear={isClear(p.settings) ? (isLightCode(p.settings) ? "dark" : "light") : undefined}>
        {/* while the first code is made the sheet stays blank: its pixels arrive on their own */}
        {s && p.text !== null ? (
          <QrImage src={s.url} modulePx={s.modulePx} wave={s.wave} alt={describe(p.content)} className="sheet-qr" />
        ) : (
          p.text === null && (
            <div className="sheet-empty">
              <span className="ghost-qr" aria-hidden />
              <Text color="secondary">{placeholders[p.content.type]}</Text>
            </div>
          )
        )}
      </div>
      <div className="canvas-status">
        <AnimatePresence mode="popLayout" initial={false}>
          {p.gif.phase === "fitting" ? (
            <motion.div key="fitting" className="status-row" {...swap}>
              <Spinner size="sm" aria-label="Compressing" />
              <Text type="supporting">Reducing size and checking frames</Text>
              <Button label="Cancel" size="sm" variant="ghost" onClick={p.onCancelGif} />
            </motion.div>
          ) : previewFailed ? (
            <motion.div key="preview" className="status-row" {...swap}>
              <ScanBadge report={s.report} checking={false} settings={p.settings} onFix={p.onFix} />
              {p.gif.phase === "building" && <Button label="Cancel" variant="ghost" size="sm" onClick={p.onCancelGif} />}
            </motion.div>
          ) : building ? (
            <motion.div key="gif" className="gif-progress" {...swap}>
              <ProgressBar
                label={verifying ? "Checking frames" : "Making the animated code"}
                isLabelHidden
                value={p.gif.done}
                max={Math.max(1, p.gif.total)}
                isIndeterminate={!p.gif.total || verifying}
                hasValueLabel
                formatValueLabel={(v, m) => verifying ? "Checking frames" : `Frame ${v} of ${m}`}
              />
              {p.gif.phase === "building" && <Button label="Cancel" variant="ghost" size="sm" onClick={p.onCancelGif} />}
            </motion.div>
          ) : (
            <motion.div key="status" className="status-row" {...swap}>
              <ScanBadge
                report={p.text === null ? null : (s?.report ?? null)}
                checking={p.checking}
                settings={p.settings}
                onFix={p.onFix}
              />
              {s && canFit && p.text !== null ? (
                <section className="gif-fit" aria-label="GIF size">
                  <Text type="supporting" color="secondary" hasTabularNumbers>
                    {fileSize(s.bytes.length)} · {p.originalSize ? "Fewer frames" : "Fewer\u00a0frames, same duration"}
                  </Text>
                  <Button
                    label={p.originalSize ? `Restore ${fileSize(p.originalSize)}` : "Fit under 10 MB"}
                    size="sm"
                    variant="secondary"
                    onClick={p.onToggleFit}
                  />
                </section>
              ) : s && p.text !== null && isLightCode(p.settings) && s.report.passed ? (
                // a light code decodes here, but not every phone will read it
                <Text type="supporting" color="secondary">
                  {p.settings.look === "picture"
                    ? "For iPhones: Android phones often miss white picture codes."
                    : "For dark backgrounds. Some Android scanner apps miss white codes."}
                </Text>
              ) : s && p.text !== null && (
                <Text type="supporting" color="secondary" hasTabularNumbers>
                  {s.side} × {s.side} px
                  {s.kind === "gif" && ` · ${fileSize(s.bytes.length)}`}
                </Text>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
}

/** The one input bar: a picture, what the code opens, and its text. */
export function Composer(p: Props) {
  const s = p.settings;
  // a light code needs a clear background, which GIFs can't have
  const colourError =
    p.error && /colours/.test(p.error)
      ? s.look === "animated" && s.clear
        ? "Animated codes need a solid background: GIFs can't be see-through. Pick a darker code colour, or make a Plain or Picture code."
        : p.error
      : null;
  const contentError = p.error && !colourError ? p.error : null;
  const want = p.settings.look === "animated" ? "a GIF or a video" : "a picture, a GIF or a video";
  return (
    <div className="composer">
      <motion.button
        type="button"
        className={`drop ${p.dragging ? "drop-over" : ""} ${p.media ? "drop-filled" : ""}`}
        onClick={p.onPick}
        whileTap={{ scale: 0.94 }}
        transition={spring}
        aria-label={p.media ? `${p.media.name}. Replace it` : `Add ${want}`}
        title={p.media ? "Replace the picture" : `Add ${want}`}
      >
        {p.media ? <img src={p.media.thumb} alt="" /> : <PhotoPlus />}
      </motion.button>
      <ContentChip value={p.content.type} onChange={(t) => p.setContent({ ...p.content, type: t })} />
      <div className="composer-fields">
        <ContentFields content={p.content} setContent={p.setContent} onPaste={p.onPaste} error={contentError} />
      </div>
      {colourError && (
        <Text color="inherit" type="supporting">
          <span className="field-error" role="alert">
            {colourError}
          </span>
        </Text>
      )}
    </div>
  );
}

function Tool({ label, children, className = "" }: { label: string; children: ReactNode; className?: string }) {
  return (
    <div className={`tool ${className}`}>
      <Text type="supporting" color="secondary">
        {label}
      </Text>
      <div className="tool-body">{children}</div>
    </div>
  );
}

/** The floating toolbar: every setting that changes the look, in one row. */
export function Tools(p: Props & { open: boolean; covered: boolean }) {
  const { settings: s, set } = p;
  const reduce = useReducedMotion();
  return (
    // always mounted, so opening the bar builds nothing: it only unfolds, on the
    // bar's spring, and inert keeps it out of reach while folded. The wrapper
    // clips, the toolbar inside keeps its padding.
    <motion.div
      className="tools-fold"
      // under a keyboard too: its arrows would move focus into a control the keys cover
      inert={!p.open || p.covered}
      initial={false}
      animate={fold(p.open, reduce)}
    >
      <div className="tools" role="group" aria-label="Code settings">
        <Tool label="Look" className="tool-look">
          <Segmented<Look>
            small
            label="Look"
            value={s.look}
            onChange={(look) => set({ look })}
            options={(["plain", "logo", "picture", "animated"] as Look[]).map((v) => ({ value: v, label: { plain: "Plain", logo: "Logo", picture: "Picture", animated: "Animated" }[v] }))}
          />
        </Tool>
        <Tool label="Colour">
          <div className="swatches" role="group" aria-label="Colour presets">
            {presets.map((pr) => (
              <motion.button
                key={pr.name}
                type="button"
                className="preset"
                title={pr.name}
                aria-label={pr.name}
                aria-pressed={s.dark === pr.dark && s.light === pr.light}
                onClick={() => set({ dark: pr.dark, light: pr.light })}
                whileTap={{ scale: 0.9 }}
                style={{ ["--dark" as string]: pr.dark, ["--light" as string]: pr.light }}
              />
            ))}
            <div className="pair" role="group" aria-label="Your colours">
              <ColourInput label="Dark" value={s.dark} onChange={(dark) => set({ dark })} />
              {/* picking a background colour makes the background solid again */}
              <ColourInput label="Light" value={s.light} clear={isClear(s)} onChange={(light) => set({ light, clear: false })} />
            </div>
          </div>
        </Tool>
        {s.look === "logo" && (
          <Tool label="Logo size" className="tool-slider">
            <Slider
              hideLabel
              label="Logo size"
              value={s.logoSize}
              min={0.1}
              max={0.3}
              step={0.01}
              onChange={(logoSize) => set({ logoSize })}
              format={(v) => `${Math.round(v * 100)}%`}
            />
          </Tool>
        )}
        {isBlended(s) && (
          <Tool label="Dots" className="tool-slider">
            <Slider
              hideLabel
              label="Dot size"
              value={effectiveDots(s)}
              min={0.2}
              max={1}
              step={0.01}
              onChange={(dotRatio) => set({ dotRatio })}
              format={(v) => `${(sizePx[effectiveSize(s)] * v).toFixed(1)} px`}
            />
          </Tool>
        )}
        <div className="tool tool-end">
          <Popover content={<More {...p} />} placement="above" width={320} label="More options">
            <Button label="More options" variant="secondary" size="sm" />
          </Popover>
        </div>
      </div>
    </motion.div>
  );
}

/**
 * The composer in one glass panel, with the toolbar while the bar has focus and
 * always once there is a code. Its own component, so opening it re-renders the
 * bar and not the page around it.
 *
 * React carries focus events through portals, so focus moving into the bar's
 * popovers and menus counts as the bar: a blur only schedules the close, a focus
 * back inside cancels it. A press on a sticker or an example leaves it open: that
 * starts a code anyway, and closing first would make the bar flicker.
 */
export function Dock(p: Props) {
  const [engaged, setEngaged] = useState(false);
  const closing = useRef(0);
  const panel = useRef<HTMLDivElement>(null);
  const pressOnStarter = useRef(false);
  const pressInside = useRef(false);
  const reduce = useReducedMotion();
  const keyboard = useKeyboardUp();
  useEffect(() => {
    // a press anywhere else on the page (the bar's menus and popovers render inside it)
    const down = (e: PointerEvent) => {
      const t = e.target instanceof Element ? e.target : null;
      pressOnStarter.current = !!t?.closest(".stickers, .fan");
      pressInside.current = !!panel.current?.contains(t);
      if (!pressInside.current && !pressOnStarter.current) setEngaged(false);
    };
    const up = () => (pressOnStarter.current = pressInside.current = false);
    document.addEventListener("pointerdown", down);
    document.addEventListener("pointerup", up);
    return () => {
      document.removeEventListener("pointerdown", down);
      document.removeEventListener("pointerup", up);
    };
  }, []);
  const open = p.text !== null || p.media !== null || engaged;
  // a keyboard neither folds the toolbar nor unfolds it: an open one stays open under the keys
  // (app.css), a folded one unfolds once they have gone, not under them as the first letter makes a code
  const [toolsOpen, setToolsOpen] = useState(open);
  if (!keyboard && toolsOpen !== open) setToolsOpen(open);
  // on load the bar rises one step after the sentence (Landing.tsx), on the same spring
  const rise = { ...spring, delay: 0.3 };
  return (
    // the dock moves and its parts fade: a fading parent would cut the glass's blur off from the page
    <motion.div className="dock" initial={{ y: 30 }} animate={{ y: 0 }} transition={rise}>
      <motion.div
        ref={panel}
        className="panel"
        data-open={open || undefined}
        initial={{ opacity: 0, maxWidth: open ? "60rem" : "40rem" }}
        animate={{ opacity: 1, maxWidth: open ? "60rem" : "40rem" }}
        transition={{ default: reduce ? unfoldReduced : unfold, opacity: rise }}
        onFocus={() => {
          clearTimeout(closing.current);
          setEngaged(true);
        }}
        onBlur={(e: FocusEvent<HTMLDivElement>) => {
          if (pressOnStarter.current) return;
          // focus going nowhere stays in the bar when the window lost it or the press was inside
          // the bar; a press elsewhere closes it (the listener above), and so does a phone
          // keyboard's Done key, which comes with no press at all
          if (e.relatedTarget === null && (!document.hasFocus() || pressInside.current)) return;
          closing.current = window.setTimeout(() => setEngaged(false));
        }}
      >
        <Composer {...p} />
        <Tools {...p} open={toolsOpen} covered={keyboard} />
      </motion.div>
      {/* folds away on the same spring: dropping out at once would jolt the page before the toolbar has grown */}
      <motion.div className="note-fold" aria-hidden={open} initial={false} animate={fold(!open, reduce)}>
        <motion.p className="note" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={rise}>
          Made and checked on your device. Nothing is uploaded.
        </motion.p>
      </motion.div>
    </motion.div>
  );
}

const square = { value: "square" as const, label: "Square" };

function More(p: Props) {
  const { settings: s, set } = p;
  const moving = !!p.media && p.media.kind !== "image";
  const note =
    moving && (s.look === "picture" || s.look === "logo")
      ? `${s.look === "logo" ? "Logo" : "Picture"} uses its first frame. Choose Animated to make it move.`
      : !moving && p.media && s.look === "animated"
        ? "A still picture doesn't move, so this makes a Picture code."
        : null;
  return (
    <div className="more">
      {p.media && (
        <Option label={p.media.name} help={note ?? undefined}>
          <div className="picture-actions">
            {isBlended(s) && (
              <Segmented<Settings["fit"]>
                small
                label="Fit"
                value={s.fit}
                onChange={(fit) => set({ fit })}
                options={[
                  { value: "cover", label: "Fill" },
                  { value: "contain", label: "Fit" },
                ]}
              />
            )}
            <Button label="Remove" variant="ghost" size="sm" onClick={p.onRemoveMedia} />
          </div>
        </Option>
      )}
      <ShapeOption
        label="Dot shape"
        value={s.moduleShape}
        onChange={(moduleShape) => set({ moduleShape })}
        options={[square, { value: "round", label: "Round" }]}
      />
      <ShapeOption
        label="Corner shape"
        value={s.finderShape}
        onChange={(finderShape) => set({ finderShape })}
        options={[square, { value: "rounded", label: "Rounded" }, { value: "round", label: "Round" }]}
      />
      {s.look !== "plain" && (
        <ShapeOption
          label={s.look === "logo" ? "Logo corners" : "Picture corners"}
          value={s.pictureCorners}
          onChange={(pictureCorners) => set({ pictureCorners })}
          options={[square, { value: "rounded", label: "Rounded" }]}
        />
      )}
      {isBlended(s) && (
        <>
          <Slider label="Picture contrast" value={s.contrast} min={0} max={2} step={0.05} onChange={(contrast) => set({ contrast })} format={(v) => v.toFixed(2)} />
          <Slider label="Picture brightness" value={s.brightness} min={0} max={2} step={0.05} onChange={(brightness) => set({ brightness })} format={(v) => v.toFixed(2)} />
          <Toggle
            label="Black and white picture"
            checked={s.mono && !isLightCode(s)}
            onChange={(mono) => set({ mono })}
            disabledMessage={isLightCode(s) ? "A white code keeps the picture's colours." : undefined}
          />
        </>
      )}
      <Background {...p} />
      <Option label="Error correction" help={s.look === "logo" && s.ec === "" ? "H, to make up for what the logo covers" : ecHelp[s.ec]}>
        <Segmented<Ec | "auto">
          small
          label="Error correction"
          value={s.ec || "auto"}
          onChange={(ec) => set({ ec: ec === "auto" ? "" : ec })}
          options={[
            { value: "auto", label: "Auto" },
            { value: "L", label: "L" },
            { value: "M", label: "M" },
            { value: "Q", label: "Q" },
            { value: "H", label: "H" },
          ]}
        />
      </Option>
      <Slider label="Margin" value={s.quietZone} min={0} max={16} step={1} onChange={(quietZone) => set({ quietZone })} format={(v) => (v === 0 ? "None" : v === 1 ? "1 square" : `${v} squares`)} />
      {s.quietZone < 4 && (
        <Text type="supporting" color="secondary">
          {isLightCode(s) ? "Put it on a plain dark surface: scanners need clear space around a code." : "Put it on a plain light surface: scanners need clear space around a code."}
        </Text>
      )}
      {s.look === "animated" && (
        <>
          <Option label="Loop">
            <Segmented<Settings["loop"]>
              small
              label="Loop"
              value={s.loop}
              onChange={(loop) => set({ loop })}
              options={[
                { value: "forever", label: "Forever" },
                { value: "once", label: "Once" },
                { value: "thrice", label: "3 times" },
              ]}
            />
          </Option>
          {p.media?.kind === "frames" && p.media.source.duration !== null && <VideoLength {...p} duration={p.media.source.duration} />}
        </>
      )}
    </div>
  );
}

/** Solid or see-through background; a see-through one takes a dark or a white code. */
function Background(p: Props) {
  const { settings: s, set } = p;
  if (s.look === "animated") {
    return (
      <Option label="Background" help="GIFs can't have a clear background.">
        <Segmented small label="Background" value="solid" onChange={() => {}} options={[{ value: "solid", label: "Solid" }, { value: "clear", label: "Clear", disabled: true }]} />
      </Option>
    );
  }
  const light = isLightCode(s);
  const help = !s.clear
    ? undefined
    : s.look === "picture"
      ? light
        ? "White modules over your picture. iPhones read it where the picture is dark; Android phones often don't. For both, make a Plain white code."
        : s.mono
          ? "Dark modules and the picture's dark parts on a see-through background. It reads on a light surface."
          : "Dark modules over your picture, with a see-through margin. It reads where the picture is light."
      : light
        ? "A white code for dark pictures. iPhones read it; some Android scanner apps don't."
        : "Lay it on a light surface: whatever is behind it shows through.";
  return (
    <Option label="Background" help={help}>
      <Segmented<"solid" | "clear">
        small
        label="Background"
        value={s.clear ? "clear" : "solid"}
        // JPEG has no transparency, so a clear code downloads as PNG
        onChange={(v) => set(v === "clear" ? { clear: true, ...(s.format === "jpeg" ? { format: "png" } : {}) } : { clear: false })}
        options={[
          { value: "solid", label: "Solid" },
          { value: "clear", label: "Clear" },
        ]}
      />
      {/* white picture codes read reliably on iPhones only, so they aren't offered; a plain one reads on Android too */}
      {s.clear && (s.look !== "picture" || light) && (
        <Button
          label={light ? "Dark code, for light surfaces" : "White code, for dark pictures"}
          variant="secondary"
          size="sm"
          onClick={() => set({ dark: light ? "#000000" : "#ffffff" })}
        />
      )}
    </Option>
  );
}

function ScanBadge({ report, checking, settings, onFix }: { report: ScanResult | null; checking: boolean; settings: Settings; onFix: (f: Fix) => void }) {
  const status = checking || !report ? null : scanStatus(report);
  const state = !status ? (checking ? "checking" : "none") : status.warning ? "warn" : "ok";
  // a clear picture code reads by its picture: bigger dots don't help, so shade
  // the picture, then give up the clear background
  const fix: Fix =
    isClear(settings) && settings.look === "picture"
      ? shadeFix(settings) !== null
        ? "shade"
        : "solid"
      : report?.lowContrast
        ? "contrast"
        : settings.look === "logo" && settings.logoSize > 0.1
          ? "logo"
          : isBlended(settings) && effectiveDots(settings) < 1
            ? "dots"
            : "ec";
  const fixLabel = {
    contrast: "Use more contrast",
    dots: "Use bigger dots",
    logo: "Use a smaller logo",
    ec: "Use stronger error correction",
    shade: isLightCode(settings) ? "Darken the picture" : "Brighten the picture",
    solid: "Use a solid background",
  }[fix];
  return (
    <motion.div layout className={`badge badge-${state}`} transition={spring} title={report?.decodedText ?? undefined}>
      <AnimatePresence mode="popLayout" initial={false}>
        <motion.span key={state} className="badge-in" {...swap}>
          {state === "checking" && (
            <>
              <Spinner size="sm" shade="inherit" aria-label="Checking" /> Checking
            </>
          )}
          {state === "ok" && (
            <>
              <Icon icon="success" size="sm" color="inherit" /> {status?.label}
            </>
          )}
          {state === "warn" && (
            <>
              <Icon icon="warning" size="sm" color="inherit" /> {status?.label}
              <Button label={fixLabel} size="sm" variant="secondary" onClick={() => onFix(fix)} />
            </>
          )}
        </motion.span>
      </AnimatePresence>
    </motion.div>
  );
}

function VideoLength(p: Props & { duration: number }) {
  const { settings: s, set, duration } = p;
  return (
    <>
      <Slider label="Frames per second" value={s.fps} min={5} max={15} step={1} onChange={(fps) => set({ fps })} format={(v) => `${v}`} />
      <Slider
        label="Length"
        value={Math.min(s.seconds, Math.ceil(duration))}
        min={1}
        max={Math.max(2, Math.min(15, Math.ceil(duration)))}
        step={1}
        onChange={(seconds) => set({ seconds })}
        format={(v) => (v >= duration ? `${Math.round(duration * 10) / 10} s (all of it)` : `${v} s`)}
      />
    </>
  );
}

type ShapeOptionProps<T extends string> = {
  label: string;
  value: T;
  onChange: (v: T) => void;
  options: { value: T; label: string }[];
};

function ShapeOption<T extends string>(p: ShapeOptionProps<T>) {
  return (
    <Option label={p.label}>
      <Segmented<T> small {...p} />
    </Option>
  );
}

function Option({ label, help, inline, children }: { label: string; help?: string; inline?: boolean; children: ReactNode }) {
  return (
    <div className={inline ? "option option-inline" : "option"}>
      <Text type="label" color="secondary">
        {label}
      </Text>
      {children}
      {help && (
        <Text type="supporting" color="secondary">
          {help}
        </Text>
      )}
    </div>
  );
}

const ecHelp: Record<Ec, string> = {
  "": "The library picks the level",
  L: "Smallest code, survives the least damage",
  M: "A good balance for most codes",
  Q: "Survives more damage, a little denser",
  H: "Survives the most damage, makes a denser code",
};

/** A native colour picker behind a swatch: Astryx has no colour input. */
function ColourInput({ label, value, clear, onChange }: { label: string; value: string; clear?: boolean; onChange: (v: string) => void }) {
  const title = clear ? `${label} colour: clear` : `${label} colour`;
  return (
    <label className="colour-input" title={title}>
      <input type="color" value={value} onChange={(e) => onChange(e.target.value)} aria-label={title} />
      <span className={clear ? "colour-dot colour-dot-clear" : "colour-dot"} style={clear ? undefined : { background: value }} aria-hidden />
    </label>
  );
}

type FieldsProps = { content: Content; setContent: (c: Content) => void; onPaste: Props["onPaste"]; error: string | null };

function ContentFields({ content: c, setContent, onPaste, error }: FieldsProps) {
  const [show, setShow] = useState(false);
  const status = error ? { type: "error" as const, message: error } : undefined;
  const first = (node: ReactNode, paste?: Props["onPaste"]) => (
    <div onPaste={paste}>{node}</div>
  );
  switch (c.type) {
    case "link":
      return first(
        <TextInput label="Link" isLabelHidden type="url" inputMode="url" placeholder="https://your-site.com" value={c.link} onChange={(link) => setContent({ ...c, link })} autoComplete="off" hasSpellCheck={false} status={status} width="100%" />,
        onPaste,
      );
    case "text":
      return first(<TextArea label="Text" isLabelHidden rows={3} placeholder="Any text" value={c.text} onChange={(text) => setContent({ ...c, text })} status={status} width="100%" />);
    case "phone":
      return first(<TextInput label="Phone number" isLabelHidden type="tel" inputMode="tel" placeholder="+33 6 12 34 56 78" value={c.phone} onChange={(phone) => setContent({ ...c, phone })} status={status} width="100%" />);
    case "location": {
      const problem = locationProblem(c.location);
      return first(<TextInput label="Latitude, longitude" isLabelHidden placeholder="48.8584, 2.2945" value={c.location} onChange={(location) => setContent({ ...c, location })} autoComplete="off" hasSpellCheck={false} status={problem ? { type: "error", message: problem } : status} width="100%" />);
    }
    case "wifi": {
      const w = c.wifi;
      const setW = (patch: Partial<Content["wifi"]>) => setContent({ ...c, wifi: { ...w, ...patch } });
      return (
        <div className="fields">
          {first(<TextInput label="Network name" value={w.ssid} onChange={(ssid) => setW({ ssid })} autoComplete="off" status={status} width="100%" />)}
          {w.security !== "nopass" && (
            <div className="input-with">
              <TextInput label="Password" type={show ? "text" : "password"} value={w.password} onChange={(password) => setW({ password })} autoComplete="off" width="100%" />
              <Button label={show ? "Hide" : "Show"} variant="ghost" size="md" onClick={() => setShow(!show)} />
            </div>
          )}
          <Segmented<Security>
            small
            label="Security"
            value={w.security}
            onChange={(security) => setW({ security })}
            options={[
              { value: "WPA", label: "WPA/WPA3" },
              { value: "WEP", label: "WEP" },
              { value: "nopass", label: "None" },
            ]}
          />
          <Toggle label="Hidden network" checked={w.hidden} onChange={(hidden) => setW({ hidden })} />
        </div>
      );
    }
    case "contact": {
      const k = c.contact;
      const setK = (patch: Partial<Content["contact"]>) => setContent({ ...c, contact: { ...k, ...patch } });
      return (
        <div className="fields">
          {first(<TextInput label="Name" value={k.name} onChange={(name) => setK({ name })} autoComplete="name" status={status} width="100%" />)}
          <TextInput label="Phone" type="tel" value={k.phone} onChange={(phone) => setK({ phone })} autoComplete="tel" width="100%" />
          <TextInput label="Email" type="email" value={k.email} onChange={(email) => setK({ email })} autoComplete="email" width="100%" />
          <TextInput label="Company" isOptional value={k.org} onChange={(org) => setK({ org })} autoComplete="organization" width="100%" />
          <TextInput label="Website" isOptional type="url" value={k.url} onChange={(url) => setK({ url })} autoComplete="url" width="100%" />
        </div>
      );
    }
    case "email": {
      const m = c.email;
      const setM = (patch: Partial<Content["email"]>) => setContent({ ...c, email: { ...m, ...patch } });
      return (
        <div className="fields">
          {first(<TextInput label="Email address" type="email" value={m.to} onChange={(to) => setM({ to })} status={status} width="100%" />)}
          <TextInput label="Subject" isOptional value={m.subject} onChange={(subject) => setM({ subject })} width="100%" />
          <TextArea label="Message" isOptional rows={2} value={m.body} onChange={(body) => setM({ body })} width="100%" />
        </div>
      );
    }
  }
}

export const canShareFiles =
  typeof navigator !== "undefined" &&
  matchMedia("(pointer: coarse)").matches &&
  !!navigator.canShare?.({ files: [new File([""], "x.png", { type: "image/png" })] });


/** Download, with format, size and copy in its menu; it sits in the top bar. */
export function Download(p: Props & { onCopied: () => void; onRebuild: () => void }) {
  const s = p.settings;
  const animated = isAnimated(p);
  const building = animated && (p.gif.phase === "waiting" || p.gif.phase === "building" || p.gif.phase === "fitting");
  const failed = animated && p.gif.phase === "error";
  // after Cancel there is no GIF yet: the button makes it again
  const stopped = animated && p.gif.phase === "idle";
  const ready = !!p.shown && p.text !== null && !building && !p.busy;
  const label = failed
    ? "Couldn't make the GIF"
    : building
      ? p.gif.phase === "fitting" ? "Compressing" : "Making the GIF"
      : stopped
        ? "Make the GIF"
        : canShareFiles
          ? "Save or share"
          : `Download ${animated ? "GIF" : downloadFormat(s).toUpperCase()}`;
  return (
    <ButtonGroup label="Download">
      <Button
        label={label}
        variant="primary"
        size="sm"
        isLoading={building}
        isDisabled={failed || (!ready && !building && !stopped)}
        onClick={stopped ? p.onRebuild : p.onDownload}
      />
      <DropdownMenu
        button={{ label: "Download options", variant: "primary", size: "sm", isIconOnly: true, icon: <Icon icon="chevronDown" size="sm" /> }}
        placement="below"
        alignment="end"
        menuWidth={220}
        menuMaxHeight={520}
      >
        {!animated && (
          <>
            <DropdownMenuGroup title="Format">
              <DropdownMenuRadioGroup label="Format" value={downloadFormat(s)} onChange={(f) => p.set({ format: f as Format })}>
                <DropdownMenuRadioItem value="png" label="PNG" />
                <DropdownMenuRadioItem value="svg" label="SVG" description="Sharp at any size, for print" />
                <DropdownMenuRadioItem value="jpeg" label="JPEG" isDisabled={isClear(s)} description={isClear(s) ? "No clear background in JPEG" : undefined} />
              </DropdownMenuRadioGroup>
            </DropdownMenuGroup>
            <DropdownMenuDivider />
          </>
        )}
        <DropdownMenuGroup title="Size">
          <DropdownMenuRadioGroup label="Size" value={effectiveSize(s)} onChange={(size) => p.set({ size: size as Size })}>
            {(["S", "M", "L"] as Size[]).map((v) => (
              <DropdownMenuRadioItem key={v} value={v} label={sizeLabel[v]} />
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuGroup>
        {!animated && s.format === "png" && (
          <>
            <DropdownMenuDivider />
            <DropdownMenuItem
              label="Copy image"
              icon={<Icon icon="copy" size="sm" />}
              isDisabled={!p.shown || p.text === null}
              onClick={async () => {
                if (await p.onCopy()) p.onCopied();
              }}
            />
          </>
        )}
      </DropdownMenu>
    </ButtonGroup>
  );
}
