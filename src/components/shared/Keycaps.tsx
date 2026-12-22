import React from "react";
import {
  bindingKeys,
  keycapLabel,
  keycapLabels,
  type OSType,
} from "@/lib/utils/keyboard";

interface KeycapsProps {
  /** The binding to draw, e.g. "option+space". */
  binding: string;
  osType: OSType;
  /** A combination still being captured: dashed, no lip. */
  partial?: boolean;
  /** Raise the keys on hover/focus of a parent `group/keycaps` control. */
  lift?: boolean;
  className?: string;
}

const KEY = "h-[30px] min-w-[30px] px-[9px] rounded-[7px] text-sm";

/** A shortcut binding drawn as physical keycaps. */
export const Keycaps: React.FC<KeycapsProps> = ({
  binding,
  osType,
  partial = false,
  lift = false,
  className = "",
}) => {
  const labels = keycapLabels(binding, osType);
  const state = partial
    ? "translate-y-[2px] shadow-none border-dashed bg-background text-text border-text"
    : `shadow-[0_2px_0_0_var(--color-text)] bg-background text-text border-text ${
        lift
          ? "group-hover/keycaps:-translate-y-px group-hover/keycaps:shadow-[0_3px_0_0_var(--color-text)] group-focus-visible/keycaps:-translate-y-px group-focus-visible/keycaps:shadow-[0_3px_0_0_var(--color-text)]"
          : ""
      }`;

  return (
    <span
      className={`inline-flex items-center gap-[4px] align-middle ${className}`}
      role="img"
      aria-label={keycapLabel(binding, osType)}
    >
      {labels.map((label, i) => (
        <span
          key={i}
          aria-hidden="true"
          className={`relative inline-flex items-center justify-center border font-semibold leading-none select-none transition-[transform,box-shadow,background-color] duration-[70ms] ease-out ${KEY} ${state}`}
        >
          {label}
        </span>
      ))}
    </span>
  );
};

/** Placeholder key shown while a shortcut is being captured. */
export const KeySlot: React.FC<React.HTMLAttributes<HTMLSpanElement>> = ({
  className = "",
  children,
  ...rest
}) => (
  <span
    aria-hidden={children ? undefined : true}
    {...rest}
    className={`inline-flex h-[30px] min-w-[88px] translate-y-[2px] items-center justify-center whitespace-nowrap rounded-[7px] border border-dashed border-text/60 px-[9px] text-sm font-semibold leading-none text-ink-2 animate-key-slot motion-reduce:animate-none ${className}`}
  >
    {children}
  </span>
);

/** While capturing: the keys pressed so far, dashed, or an empty slot before any. */
export const CapturedKeys: React.FC<{
  partial: string;
  osType: OSType;
  className?: string;
  /** Words in the empty slot, announced. */
  slotLabel?: string;
}> = ({ partial, osType, className = "", slotLabel }) =>
  bindingKeys(partial).length ? (
    <Keycaps binding={partial} osType={osType} partial className={className} />
  ) : (
    <KeySlot role={slotLabel ? "status" : undefined} className={className}>
      {slotLabel}
    </KeySlot>
  );
