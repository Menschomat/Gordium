import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { countCodePoints, greetName } from './greet';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

const mockedInvoke = vi.mocked(invoke);

describe('countCodePoints', () => {
  it('trims surrounding whitespace and counts Unicode scalar values', () => {
    expect(countCodePoints('  Alice  ')).toBe(5);
    expect(countCodePoints('  🙂🙂  ')).toBe(2);
    expect(countCodePoints('   \t\n  ')).toBe(0);
    expect(countCodePoints('é'.repeat(80))).toBe(80);
  });
});

describe('greetName', () => {
  beforeEach(() => {
    mockedInvoke.mockReset();
  });

  it('calls the greet command with the name payload and returns the string response', async () => {
    mockedInvoke.mockResolvedValueOnce('Hello, Alice!');

    const result = await greetName('Alice');

    expect(mockedInvoke).toHaveBeenCalledTimes(1);
    expect(mockedInvoke).toHaveBeenCalledWith('greet', { name: 'Alice' });
    expect(result).toEqual({ ok: true, message: 'Hello, Alice!' });
  });

  it('returns unexpected_error when the response payload is not a string', async () => {
    mockedInvoke.mockResolvedValueOnce({ message: 'Hello, Alice!' });

    const result = await greetName('Alice');

    expect(result).toEqual({ ok: false, code: 'unexpected_error' });
  });

  it('maps known rejection codes safely', async () => {
    mockedInvoke.mockRejectedValueOnce('empty_name');
    expect(await greetName('')).toEqual({ ok: false, code: 'empty_name' });

    mockedInvoke.mockRejectedValueOnce('name_too_long');
    expect(await greetName('a'.repeat(81))).toEqual({ ok: false, code: 'name_too_long' });
  });

  it('maps unknown errors to unexpected_error without leaking raw messages', async () => {
    mockedInvoke.mockRejectedValueOnce(new Error('sensitive internal detail'));

    const result = await greetName('Alice');

    expect(result).toEqual({ ok: false, code: 'unexpected_error' });
  });
});
