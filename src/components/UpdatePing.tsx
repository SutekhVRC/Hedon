import type { ReactNode } from "react";
import { UpdateArrow } from "./StatusMarks";

export default function UpdatePing({
  children,
  canUpdate,
}: {
  children: ReactNode;
  canUpdate: boolean;
}) {
  return (
    <div className={`relative select-none ${canUpdate && "cursor-pointer"}`}>
      {children}
      {/* An update is ready: a small arrow, no pinging light */}
      {canUpdate && (
        <UpdateArrow className="absolute -right-1 -top-1 h-2.5 w-2.5" />
      )}
    </div>
  );
}
