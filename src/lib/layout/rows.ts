import type { LyricLine, LyricWord } from '../types';
import { type Facts, fill, type Sung } from './facts';
import type { Style } from './style';

export interface Row {
  key: string;
  role: 'sung' | 'singing' | 'upcoming';
  text: string;
  dots: boolean;
  words: TimedWord[];
}

export interface TimedWord {
  text: string;
  startMs: number;
  endMs: number;
}

const SLOWEST_MS_PER_LETTER = 130;

export function rows(facts: Facts, style: Style): Row[] {
  const { sung, values } = facts;
  if (!sung) {
    return style.idle.slice(0, 1 + style.after).map((template, i) => {
      const text = fill(template, values);
      const role = i === 0 ? 'singing' : 'upcoming';
      return { key: `idle ${i} ${values.title}`, role, text, dots: false, words: [] };
    });
  }
  const { lines, index } = sung;
  const around = (part: { line: LyricLine; i: number }[], role: Row['role']): Row[] =>
    part.map(({ line, i }) => ({ key: `${i}`, role, text: line.text, dots: false, words: [] }));
  const withWords = lines.map((line, i) => ({ line, i })).filter(({ line }) => line.text !== '');
  const before = withWords.filter(({ i }) => i < index);
  const after = withWords.filter(({ i }) => i > index);

  const text = lines[index]?.text ?? '';
  const dots = text === '' && style.pause === 'dots';
  const current: Row = {
    key: `${index}`,
    role: 'singing',
    text: text || (dots ? '' : fill(style.pause, values)),
    dots,
    words: style.words === 'none' ? [] : timedWords(sung, style.guessWords),
  };
  return [
    ...around(style.before > 0 ? before.slice(-style.before) : [], 'sung'),
    current,
    ...around(after.slice(0, style.after), 'upcoming'),
  ];
}

export function timedWords({ lines, index, endMs }: Sung, guess: boolean): TimedWord[] {
  const line = lines[index];
  if (!line) return [];
  if (line.words.length > 0) {
    return line.words.map((word, i, words) => ({
      text: word.text,
      startMs: word.timeMs,
      endMs: endOf(word, words[i + 1], endMs),
    }));
  }
  if (!guess || line.timeMs === null) return [];
  const parts = line.text.match(
    /[\u3040-\u30ff\u3400-\u9fff]\s*|[^\s\u3040-\u30ff\u3400-\u9fff]+\s*/g,
  );
  const letters = line.text.length;
  const lengthMs = Math.min(endMs - line.timeMs, letters * SLOWEST_MS_PER_LETTER);
  let at = line.timeMs;
  return (parts ?? []).map((text) => {
    const startMs = at;
    at += (text.length / letters) * lengthMs;
    return { text, startMs, endMs: at };
  });
}

function endOf(word: LyricWord, next: LyricWord | undefined, lineEndMs: number): number {
  const end = word.endMs ?? next?.timeMs ?? lineEndMs;
  return Number.isFinite(end) ? end : word.timeMs + word.text.length * SLOWEST_MS_PER_LETTER;
}

export function sungPart({ startMs, endMs }: TimedWord, ms: number): number {
  if (ms <= startMs) return 0;
  return ms >= endMs ? 1 : (ms - startMs) / (endMs - startMs);
}
