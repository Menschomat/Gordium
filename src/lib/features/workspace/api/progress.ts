import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export const TASK_PROGRESS_EVENT = 'gordium://task-progress';

export interface TaskProgressEvent {
  taskId: string;
  title: string;
  detail: string | null;
  current: number;
  total: number | null;
  done: boolean;
  cancellable: boolean;
}

export async function listenTaskProgress(
  onEvent: (event: TaskProgressEvent) => void,
): Promise<UnlistenFn> {
  try {
    return await listen<TaskProgressEvent>(TASK_PROGRESS_EVENT, (msg) => {
      onEvent(msg.payload);
    });
  } catch {
    // Allow running in plain browser dev / tests where Tauri IPC is absent.
    return () => {};
  }
}
