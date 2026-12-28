import type { Kind } from './spec';

export const BLOCKS: Record<Kind, { title: string; icon: string; fresh?: object }> = {
  text: { title: 'Text', icon: 'E8D2', fresh: { text: '{title}' } },
  lyrics: { title: 'Lyrics', icon: 'E8BD', fresh: { lyrics: true, after: 0 } },
  art: { title: 'Cover', icon: 'E93C', fresh: { art: 34, radius: 4 } },
  buttons: {
    title: 'Buttons',
    icon: 'E768',
    fresh: { buttons: ['previous', 'playPause', 'next'] },
  },
  progress: {
    title: 'Progress bar',
    icon: 'E9D9',
    fresh: { progress: 2, color: 'accent', click: 'seek' },
  },
  image: { title: 'Picture', icon: 'E8B9', fresh: { image: 'logo.png', size: 24 } },
  spacer: { title: 'Space', icon: 'E76F', fresh: { spacer: 12 } },
  custom: { title: 'Own block', icon: 'E943', fresh: { custom: 'record' } },
  row: { title: 'Row', icon: 'E784' },
  column: { title: 'Column', icon: 'E8FD' },
};
