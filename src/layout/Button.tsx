import { tipAttrs } from "@/components/HoverTips";
import { ButtonHTMLAttributes, forwardRef } from "react";
import { cn } from "../lib/utils";

const variants = {
  // The one main action on a screen: a solid raised key, no outline, tinted
  // with the accent on hover (like the status bar and sidebar)
  primary:
    "bg-theme-raised text-theme-text hover:bg-theme-primary/15 disabled:hover:bg-theme-raised",
  // Everything else: the same key, a neutral hover
  secondary:
    "bg-theme-raised text-theme-text hover:bg-theme-text/[0.08] disabled:hover:bg-theme-raised",
  // Destructive actions: the same quiet key, red only once hovered
  danger:
    "bg-theme-raised text-theme-text hover:bg-theme-danger/15 hover:text-theme-danger disabled:hover:bg-theme-raised disabled:hover:text-theme-text",
  // A destructive action asking "Click again": red, as it's one click away
  confirm:
    "bg-theme-danger/20 text-theme-danger hover:bg-theme-danger/30 disabled:hover:bg-theme-danger/20",
};

const sizes = {
  md: "m-2 px-3.5 py-1",
  // Inside a row or a field, beside what it acts on: no margin
  sm: "px-2.5 py-1 text-[12.5px]",
};

export type ButtonVariant = keyof typeof variants;
export type ButtonSize = keyof typeof sizes;

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variant?: ButtonVariant;
  size?: ButtonSize;
  /** While disabled, its tip: why it can't be used yet, and what would
   *  make it work */
  whyDisabled?: string;
};

// forwardRef so Radix triggers (popovers, tooltips) can anchor to it
const Button = forwardRef<HTMLButtonElement, ButtonProps>(function Button(
  {
    variant = "primary",
    size = "md",
    whyDisabled,
    className,
    children,
    ...props
  },
  ref,
) {
  const button = (
    <button
      ref={ref}
      {...props}
      className={cn(
        "inline-flex items-center justify-center gap-1.5 rounded-md font-semibold transition-all duration-200 active:scale-[0.97] disabled:cursor-not-allowed disabled:opacity-40 disabled:shadow-none disabled:active:scale-100",
        sizes[size],
        variants[variant],
        className,
      )}
    >
      {children}
    </button>
  );
  // A disabled button gets no pointer events: its tip goes on a wrapper
  const tip = props.disabled
    ? (whyDisabled ?? (props as Record<string, unknown>)["data-tip"])
    : undefined;
  return typeof tip === "string" ? (
    <span className="inline-flex" {...tipAttrs(tip)}>
      {button}
    </span>
  ) : (
    button
  );
});

export default Button;
