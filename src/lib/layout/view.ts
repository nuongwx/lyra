import type { Action } from './actions';
import type { Custom, Values } from './custom';
import type { Facts } from './facts';
import type { Style } from './style';

export interface View {
  facts: Facts;
  width: number;
  cover: string | null;
  marks?: boolean;
  run: (action: Action) => void;
  style: (name: string | true) => Partial<Style>;
  custom: (block: { value: string; options?: Values }) => {
    html: string;
    custom: Custom;
    options: Values;
  };
  theme: string;
  report: (problem: string) => void;
  resting: boolean;
  stuck: (name: string) => void;
  picture: (path: string) => Promise<string>;
}
