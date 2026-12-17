// The site's controls, built on Astryx components. The signatures stay the
// site's own, so Studio and Landing don't depend on Astryx's prop names.
import type { ReactNode } from "react";
import { Collapsible } from "@astryxdesign/core/Collapsible";
import { DropdownMenu, DropdownMenuRadioGroup, DropdownMenuRadioItem } from "@astryxdesign/core/DropdownMenu";
import { SegmentedControl, SegmentedControlItem } from "@astryxdesign/core/SegmentedControl";
import { Slider as AxSlider } from "@astryxdesign/core/Slider";
import { Switch } from "@astryxdesign/core/Switch";
import { Text } from "@astryxdesign/core/Text";
import { type ContentType, typeLabels } from "../lib/content";

export const spring = { type: "spring", bounce: 0, duration: 0.4 } as const;

/**
 * The bar opening and closing: slower than `spring`, with a little carry past
 * the end, and the same spring for its width and its height so they move as
 * one. A spring keeps its velocity when focus flips mid-way.
 */
export const unfold = { type: "spring", duration: 0.6, bounce: 0.2 } as const;
/** Reduced motion: the bar's size changes at once, only its content fades. */
export const unfoldReduced = { duration: 0 } as const;
const easeOut = [0.23, 1, 0.32, 1] as const;
/** The settings fade in once the bar has begun to open, and out before it closes. */
export const unfoldFade = { in: { duration: 0.3, ease: easeOut, delay: 0.08 }, out: { duration: 0.15, ease: easeOut } } as const;
/** Height and fade for what folds with the bar: the toolbar in as it opens, the note under it out. */
export const fold = (shown: boolean, reduce: boolean | null) => {
  const height = reduce ? unfoldReduced : unfold;
  return shown ? { height: "auto", opacity: 1, transition: { height, opacity: unfoldFade.in } } : { height: 0, opacity: 0, transition: { height, opacity: unfoldFade.out } };
};

/** A fast, crisp crossfade for small state changes (labels, badges, icons). */
export const swap = {
  initial: { opacity: 0, filter: "blur(2px)" },
  animate: { opacity: 1, filter: "blur(0px)" },
  exit: { opacity: 0, filter: "blur(2px)" },
  transition: { duration: 0.16, ease: [0.23, 1, 0.32, 1] as const },
};

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  small,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; disabled?: boolean; icon?: ReactNode }[];
  onChange: (v: T) => void;
  small?: boolean;
}) {
  return (
    <SegmentedControl label={label} value={value} onChange={(v) => onChange(v as T)} size={small ? "sm" : "md"} layout="fill">
      {options.map((o) => (
        <SegmentedControlItem key={o.value} value={o.value} label={o.label} icon={o.icon} isDisabled={o.disabled} />
      ))}
    </SegmentedControl>
  );
}

export function Toggle({ label, checked, onChange, disabledMessage }: { label: string; checked: boolean; onChange: (v: boolean) => void; disabledMessage?: string }) {
  return (
    <Switch
      label={label}
      value={checked}
      onChange={(c) => onChange(c)}
      isDisabled={disabledMessage !== undefined}
      disabledMessage={disabledMessage}
      labelPosition="start"
      labelSpacing="spread"
      width="100%"
    />
  );
}

export function Slider({
  label,
  value,
  min,
  max,
  step,
  onChange,
  format,
  hideLabel,
}: {
  label: string;
  hideLabel?: boolean;
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
  format: (v: number) => string;
}) {
  return (
    <AxSlider
      label={label}
      isLabelHidden={hideLabel}
      value={value}
      min={min}
      max={max}
      step={step}
      onChange={(v: number) => onChange(v)}
      formatValue={format}
      valueDisplay="text"
      width="100%"
    />
  );
}

/** "More options": closed by default. */
export function Disclosure({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Collapsible
      trigger={
        <Text type="label" weight="semibold">
          {title}
        </Text>
      }
      defaultIsOpen={false}
      className="disclosure"
    >
      <div className="disclosure-inner">{children}</div>
    </Collapsible>
  );
}

const typeOrder: ContentType[] = ["link", "text", "wifi", "contact", "email", "phone", "location"];

/** The content-type menu. */
export function ContentChip({ value, onChange }: { value: ContentType; onChange: (t: ContentType) => void }) {
  return (
    <div className="chip-wrap">
      <DropdownMenu button={{ label: typeLabels[value], size: "sm", variant: "ghost", icon: <TypeIcon type={value} /> }} menuWidth={200}>
        <DropdownMenuRadioGroup label="What the code opens" value={value} onChange={(t) => onChange(t as ContentType)}>
          {typeOrder.map((t) => (
            <DropdownMenuRadioItem key={t} value={t} label={typeLabels[t]} icon={<TypeIcon type={t} />} />
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenu>
    </div>
  );
}

const icons: Record<ContentType, string> = {
  link: "M6.5 9.5 9.5 6.5M7 4.5l1-1a2.5 2.5 0 0 1 3.5 3.5l-1 1M9 11.5l-1 1A2.5 2.5 0 0 1 4.5 9l1-1",
  text: "M3.5 4.5h9M3.5 8h9M3.5 11.5h6",
  wifi: "M2.5 6.5a8 8 0 0 1 11 0M4.5 8.7a5 5 0 0 1 7 0M6.6 10.8a2 2 0 0 1 2.8 0M8 12.8h.01",
  contact: "M8 8a2.3 2.3 0 1 0 0-4.6A2.3 2.3 0 0 0 8 8Zm-4 4.8c.6-2 2.1-3 4-3s3.4 1 4 3",
  email: "M2.5 4.5h11v7h-11zM2.5 4.8 8 9l5.5-4.2",
  phone: "M5 2.5h2l1 2.5-1.3 1a6 6 0 0 0 3.3 3.3l1-1.3 2.5 1v2a1 1 0 0 1-1 1A10 10 0 0 1 4 3.5a1 1 0 0 1 1-1Z",
  location: "M8 13.5s4.5-4 4.5-7.5a4.5 4.5 0 0 0-9 0c0 3.5 4.5 7.5 4.5 7.5ZM8 7.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3Z",
};

export function TypeIcon({ type }: { type: ContentType }) {
  return <Glyph d={icons[type]} />;
}

/** The site's own icons: 16 px, 1.5 stroke, drawn to match Astryx's set. */
export function Glyph({ d }: { d: string }) {
  return (
    <svg className="glyph" width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <path d={d} fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
