import React, {
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useTranslation } from "react-i18next";
import { useEscapeLayer } from "@/hooks/useEscapeLayer";

export interface DropdownOption {
  value: string;
  label: string;
  description?: string;
  disabled?: boolean;
}

interface DropdownProps {
  options: DropdownOption[];
  className?: string;
  menuClassName?: string;
  selectedValue: string | null;
  onSelect: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
  onOpen?: () => void;
  /** A filter box at the top of the open menu; its placeholder names it. */
  searchPlaceholder?: string;
}

const GAP = 4;
const EDGE = 8;
/** About fifteen rows; a longer list scrolls. */
const MAX_HEIGHT = 225;

/** The visible box a menu must fit in: its scroll area, within the window. */
const visibleBounds = (el: HTMLElement) => {
  let top = 0;
  let bottom = window.innerHeight;
  for (let p = el.parentElement; p; p = p.parentElement) {
    const { overflowY } = getComputedStyle(p);
    if (overflowY === "auto" || overflowY === "scroll") {
      const box = p.getBoundingClientRect();
      top = Math.max(top, box.top);
      bottom = Math.min(bottom, box.bottom);
      break;
    }
  }
  return { top, bottom };
};

export const Dropdown: React.FC<DropdownProps> = ({
  options,
  selectedValue,
  onSelect,
  className = "",
  menuClassName,
  placeholder = "Select an option...",
  disabled = false,
  onOpen,
  searchPlaceholder,
}) => {
  const { t } = useTranslation();
  const menuId = useId();
  const [isOpen, setIsOpen] = useState(false);
  const [above, setAbove] = useState(false);
  const [maxHeight, setMaxHeight] = useState(MAX_HEIGHT);
  const [query, setQuery] = useState("");
  const dropdownRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const filterRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (
        dropdownRef.current &&
        !dropdownRef.current.contains(event.target as Node)
      ) {
        setIsOpen(false);
      }
    };
    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  // Opens upward when its scroll area has no room below and more above, so
  // the last menu on a page stays in view.
  const place = useCallback(() => {
    const trigger = triggerRef.current;
    const menu = menuRef.current;
    const list = listRef.current;
    if (!trigger || !menu || !list) return;
    const box = trigger.getBoundingClientRect();
    const bounds = visibleBounds(trigger);
    const roomBelow = bounds.bottom - box.bottom - EDGE;
    const roomAbove = box.top - bounds.top - EDGE;
    const full = menu.offsetHeight - list.clientHeight + list.scrollHeight;
    const needed = Math.min(full, MAX_HEIGHT) + GAP;
    const up = needed > roomBelow && roomAbove > roomBelow;
    setAbove(up);
    // Where neither side has room, the list shortens and scrolls.
    setMaxHeight(
      Math.max(0, Math.min(MAX_HEIGHT, (up ? roomAbove : roomBelow) - GAP)),
    );
  }, []);

  useLayoutEffect(() => {
    if (isOpen) place();
  }, [isOpen, place]);

  useEffect(() => {
    if (isOpen) filterRef.current?.focus();
  }, [isOpen]);

  useEffect(() => {
    if (!isOpen) return;
    window.addEventListener("resize", place);
    return () => window.removeEventListener("resize", place);
  }, [isOpen, place]);

  useEscapeLayer(isOpen && !disabled, () => {
    setIsOpen(false);
    triggerRef.current?.focus();
  });

  const needle = query.trim().toLocaleLowerCase();
  const shown = needle
    ? options.filter((option) =>
        option.label.toLocaleLowerCase().includes(needle),
      )
    : options;

  const selectedOption = options.find(
    (option) => option.value === selectedValue,
  );

  const handleSelect = (value: string) => {
    onSelect(value);
    setIsOpen(false);
  };

  const handleToggle = () => {
    if (disabled) return;
    if (!isOpen) {
      onOpen?.();
      setQuery("");
    }
    setIsOpen(!isOpen);
  };

  return (
    <div className={`relative ${className}`} ref={dropdownRef}>
      <button
        type="button"
        ref={triggerRef}
        className={`px-2 py-[5px] text-sm font-semibold bg-wash border border-line-strong rounded-md min-w-[200px] w-full text-start grid grid-cols-[1fr_auto] gap-2 items-center transition-all duration-150 ${
          disabled
            ? "opacity-50 cursor-not-allowed"
            : "hover:bg-logo-primary/10 cursor-pointer hover:border-logo-primary"
        }`}
        onClick={handleToggle}
        disabled={disabled}
        // WebKit focuses a clicked button only when it has a tabindex.
        tabIndex={0}
        aria-haspopup="listbox"
        aria-expanded={isOpen}
        aria-controls={isOpen ? menuId : undefined}
      >
        <span className="truncate">{selectedOption?.label || placeholder}</span>
        <svg
          className={`w-4 h-4 transition-transform duration-200 ${isOpen ? "transform rotate-180" : ""}`}
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth={2}
            d="M19 9l-7 7-7-7"
          />
        </svg>
      </button>
      {isOpen && !disabled && (
        <div
          ref={menuRef}
          style={{ maxHeight }}
          className={`absolute ${above ? "bottom-full mb-1" : "top-full mt-1"} flex flex-col bg-background border border-line rounded-lg shadow-lg z-50 p-1 ${
            menuClassName ?? "left-0 right-0"
          }`}
        >
          {searchPlaceholder && (
            // Filters as it changes and selects nothing, so Enter and an
            // input method's own keys need no handling; Escape closes.
            <input
              ref={filterRef}
              type="text"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              placeholder={searchPlaceholder}
              aria-label={searchPlaceholder}
              aria-controls={menuId}
              spellCheck={false}
              className="mb-1 w-full shrink-0 rounded-md border border-line bg-wash px-2 py-1 text-sm focus:outline-none focus:border-logo-primary"
            />
          )}
          <div
            ref={listRef}
            id={menuId}
            role="listbox"
            className="min-h-0 overflow-y-auto"
          >
            {shown.length === 0 ? (
              <div className="px-2 py-1.5 text-sm text-ink-2">
                {t("common.noOptionsFound")}
              </div>
            ) : (
              shown.map((option) => {
                const isChosen = selectedValue === option.value;
                return (
                  <button
                    key={option.value}
                    type="button"
                    role="option"
                    aria-selected={isChosen}
                    className={`flex w-full items-center gap-2 rounded-md px-2 text-sm text-start transition-colors duration-150 ${
                      option.description ? "py-2" : "py-1.5"
                    } ${isChosen ? "bg-logo-primary/15" : "hover:bg-wash"} ${
                      option.disabled ? "opacity-50 cursor-not-allowed" : ""
                    }`}
                    onClick={() => handleSelect(option.value)}
                    disabled={option.disabled}
                  >
                    <span className="min-w-0 flex-1">
                      <span
                        className={`block whitespace-normal break-words ${
                          isChosen ? "font-semibold" : ""
                        }`}
                      >
                        {option.label}
                      </span>
                      {option.description && (
                        <span className="mt-0.5 block whitespace-normal text-xs font-normal leading-snug text-ink-2">
                          {option.description}
                        </span>
                      )}
                    </span>
                    {isChosen && (
                      <svg
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        strokeWidth={2.2}
                        strokeLinecap="round"
                        strokeLinejoin="round"
                        aria-hidden="true"
                        className="shrink-0 text-ink-2"
                      >
                        <path d="M5 12.5l4.5 4.5L19 7.5" />
                      </svg>
                    )}
                  </button>
                );
              })
            )}
          </div>
        </div>
      )}
    </div>
  );
};
