import { invoke } from '@tauri-apps/api/core';

export const MAX_GREETING_NAME_LENGTH = 80;

export type GreetingErrorCode = 'empty_name' | 'name_too_long' | 'unexpected_error';

export type GreetingResult = { ok: true; message: string } | { ok: false; code: GreetingErrorCode };

export function countCodePoints(value: string): number {
  return Array.from(value.trim()).length;
}

function toGreetingErrorCode(error: unknown): GreetingErrorCode {
  if (error === 'empty_name' || error === 'name_too_long') {
    return error;
  }
  return 'unexpected_error';
}

export async function greetName(name: string): Promise<GreetingResult> {
  try {
    const response = await invoke<unknown>('greet', { name });
    if (typeof response !== 'string') {
      return { ok: false, code: 'unexpected_error' };
    }
    return { ok: true, message: response };
  } catch (error: unknown) {
    return { ok: false, code: toGreetingErrorCode(error) };
  }
}
