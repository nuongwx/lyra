import { convertFileSrc, invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

import type { Action } from './layout/actions';
import type { LyricsState, Preferences, Song, WidgetSettings } from './types';

export interface Listener {
  playback(song: Song | null): void;
  lyrics(state: LyricsState): void;
  preferences(preferences: Preferences): void;
  cover(address: string | null): void;
  called(): void;
}

const preview = () => import('./preview');

export async function connect(listener: Listener): Promise<void> {
  if (!isTauri()) {
    if (import.meta.env.DEV) (await preview()).connect(listener);
    return;
  }
  let shown: string | null = null;
  const loadCover = async () => {
    const next = toAddress(await invoke<ArrayBuffer>('cover'));
    listener.cover(next);
    if (shown) URL.revokeObjectURL(shown);
    shown = next;
  };

  await listen<Preferences>('preferences', (event) => {
    listener.preferences(event.payload);
  });
  await listen<LyricsState>('lyrics', (event) => {
    listener.lyrics(event.payload);
  });
  await listen<Song | null>('playback', (event) => {
    listener.playback(event.payload);
  });
  await listen('called', () => {
    listener.called();
  });
  await listen('cover', () => void loadCover());
  const now = await invoke<{
    playback: Song | null;
    lyrics: LyricsState;
    preferences: Preferences;
  }>('now');
  listener.preferences(now.preferences);
  listener.lyrics(now.lyrics);
  listener.playback(now.playback);
  await loadCover();
}

export async function act(action: Action): Promise<void> {
  if (isTauri()) await invoke('act', { action });
  else if (import.meta.env.DEV) (await preview()).act(action);
}

export async function setSongOffset(offsetMs: number): Promise<void> {
  if (isTauri()) await invoke('set_song_offset', { offsetMs });
  else if (import.meta.env.DEV) (await preview()).setSongOffset(offsetMs);
}

export type FileKind = 'layout' | 'style' | 'block';

export async function setWidget(setting: keyof WidgetSettings, value: unknown): Promise<void> {
  if (isTauri()) await invoke('set_widget', { setting, value });
  else if (import.meta.env.DEV) (await preview()).setWidget(setting, value);
}

export async function saveFile(kind: FileKind, name: string, text: string): Promise<void> {
  if (isTauri()) await invoke('save_file', { kind, name, text });
  else if (import.meta.env.DEV) (await preview()).saveFile(kind, name, text);
}

export async function newFile(kind: FileKind, name: string, text: string): Promise<void> {
  if (isTauri()) await invoke('new_file', { kind, name, text });
  else if (import.meta.env.DEV) (await preview()).saveFile(kind, name, text);
}

export async function originalFile(kind: FileKind, name: string): Promise<string | null> {
  if (isTauri()) return invoke('original_file', { kind, name });
  return import.meta.env.DEV ? (await preview()).originalFile(kind, name) : null;
}

export async function editFile(kind: FileKind, name: string): Promise<void> {
  if (!isTauri()) throw new Error('There are no files in the browser');
  await invoke('edit_file', { kind, name });
}

export function blockPage(name: string, html: string): { src?: string; srcdoc?: string } {
  if (isTauri()) return { src: convertFileSrc(`${name}.html`, 'block') };
  return import.meta.env.DEV ? { srcdoc: devPage(html) } : {};
}

let devPage = (html: string) => html;
if (import.meta.env.DEV && !isTauri()) {
  const { default: runtime } = await import('../../blocks/lyra.js?raw');
  devPage = (html) => `<!doctype html><script>${runtime}</script>${html}`;
}

export const previewed = () => invoke<Preferences>('previewed');

export const previewReady = (problem: string, height: number) =>
  invoke('preview_ready', { problem, height });

const pictures = new Map<string, Promise<string>>();

export function loadPicture(path: string): Promise<string> {
  const known = pictures.get(path);
  if (known) return known;
  const picture = invoke<ArrayBuffer>('image', { path }).then((bytes) => {
    const address = toAddress(bytes);
    if (!address) throw new Error(`${path} is empty`);
    return address;
  });
  pictures.set(path, picture);
  picture.catch(() => pictures.delete(path));
  return picture;
}

function toAddress(bytes: ArrayBuffer): string | null {
  if (bytes.byteLength === 0) return null;
  const isSvg = new Uint8Array(bytes)[0] === '<'.charCodeAt(0);
  return URL.createObjectURL(new Blob([bytes], isSvg ? { type: 'image/svg+xml' } : {}));
}
