import { choice, number, numberOr, type Rules } from './layout/rules';

export const WIDGET: Rules = {
  display: number(1, 9, 'Which taskbar. 1 is the main display, the others count from the left.'),
  position: choice(
    ['apps', 'center', 'tray'],
    'Next to the app buttons, in the middle, or next to the tray.',
  ),
  width: number(60, 1000, 'In pixels. Shrinks when there is less room.'),
  minWidth: number(40, 600, 'Hides when there is less room than this.'),
  margin: number(0, 100, 'Distance from the app buttons and the tray.'),
  hideAfterPausedMinutes: {
    ...numberOr(number(0, 120, ''), 'never', 'Hides this many minutes after the music stops.'),
    control: { type: 'number', min: 0, max: 120, also: 'never', start: 5 },
  },
};

export const LABELS: Record<string, string> = {
  minWidth: 'Smallest width',
  hideAfterPausedMinutes: 'Hide after a pause',
  color: 'Colour',
  shadowColor: 'Shadow colour',
  outlineColor: 'Outline colour',
  of: 'Follows',
  art: 'Size',
  progress: 'Thickness',
  spacer: 'Size',
  custom: 'Block',
  css: 'Own CSS',
  class: 'Name for CSS',
  image: 'File',
  lyrics: 'Style',
  when: 'Only when',
  click: 'A click does',
  cjkFont: 'Font for Chinese, Japanese, Korean',
  otherSize: 'Size of other lines',
  otherWeight: 'Weight of other lines',
  long: 'Long lines',
  words: 'Words as they are sung',
  guessWords: 'Guess the word timing',
};
