import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export const setExpanded = (expanded: boolean) =>
  invoke<void>("set_expanded", { expanded });

export const onNotchState = (
  cb: (expanded: boolean) => void,
): Promise<UnlistenFn> =>
  listen<{ expanded: boolean }>("notch://state", (event) =>
    cb(event.payload.expanded),
  );
