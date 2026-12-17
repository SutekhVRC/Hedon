import { forwardRef, type HTMLAttributes } from "react";
import { cn } from "../lib/utils";

/*
 * Buttons side by side, as one raised key in parts with a dark line
 * between them, like the power and stop key in the sidebar. Put
 * the buttons straight in (a Button, or an IconButton with tone="key");
 * .key-bar in index.css squares their corners and joins them.
 */
const KeyBar = forwardRef<HTMLDivElement, HTMLAttributes<HTMLDivElement>>(
  function KeyBar({ className, children, ...props }, ref) {
    return (
      <div
        ref={ref}
        role="group"
        {...props}
        className={cn("key-bar", className)}
      >
        {children}
      </div>
    );
  },
);

export default KeyBar;
