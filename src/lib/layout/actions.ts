export type Action = ActionName | { open: string } | { seek: number };

interface About {
  icon: string;
  label: string;
}

export const ACTIONS = {
  playPause: { icon: 'play', label: 'Play or pause' },
  next: { icon: 'next', label: 'Next song' },
  previous: { icon: 'previous', label: 'Previous song' },
  shuffle: { icon: 'shuffle', label: 'Shuffle' },
  repeat: { icon: 'repeat', label: 'Repeat' },
  openLyrics: { icon: 'lyrics', label: 'Open lyrics' },
  openPlayer: { icon: 'open', label: 'Open the player' },
  menu: { icon: 'more', label: 'Menu' },
  customize: { icon: 'settings', label: 'Customize' },
} as const satisfies Record<string, About>;

export type ActionName = keyof typeof ACTIONS;

export function isActionName(name: string): name is ActionName {
  return Object.hasOwn(ACTIONS, name);
}

export const ICONS: Record<string, string> = {
  play: 'E768',
  pause: 'E769',
  next: 'E893',
  previous: 'E892',
  shuffle: 'E8B1',
  repeat: 'E8EE',
  repeatOne: 'E8ED',
  lyrics: 'E8BD',
  open: 'E8A7',
  more: 'E712',
  folder: 'E8B7',
  music: 'E8D6',
  heart: 'EB51',
  star: 'E734',
  link: 'E71B',
  globe: 'E774',
  home: 'E80F',
  search: 'E721',
  settings: 'E713',
  volume: 'E767',
  headphones: 'E7F6',
  game: 'E7FC',
  mail: 'E715',
  calculator: 'E8EF',
};

export function glyph(icon: string): string {
  return String.fromCodePoint(parseInt(ICONS[icon] ?? icon, 16));
}
