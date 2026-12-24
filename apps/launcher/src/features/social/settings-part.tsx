// A part of the friends' settings that is not a list of rows (a grid of pictures, sessions, a button):
// the settings pages' own group (features/settings/row.tsx) with room under its heading.
import type { ReactNode, Ref } from "react";
import { Group } from "@/features/settings/row";

export function Section({
  title,
  setting,
  ref,
  children,
}: {
  title: string;
  /** Its name for a landing in Settings (Ctrl+K; features/settings/setting-rows.ts). */
  setting?: string;
  ref?: Ref<HTMLDivElement>;
  children: ReactNode;
}) {
  return (
    <Group title={title} setting={setting} ref={ref}>
      <div className="pt-2">{children}</div>
    </Group>
  );
}
