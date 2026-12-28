type Group = CSSRule & { cssRules: CSSRuleList };

export function prepareCss(text: string): string {
  if (text.trim() === '') return '';
  const plain = text.replace(/\/\*[\s\S]*?\*\//g, ' ');
  if (plain.split('{').length !== plain.split('}').length) {
    throw new Error('There is a { or } missing');
  }
  for (const [, name = '', value = ''] of plain.matchAll(/([\w-]+)\s*:\s*([^;{}]+?)\s*(?=[;}])/g)) {
    const usual = value.replace(/\s*!important$/, '');
    if (!name.startsWith('--') && !CSS.supports(name, usual)) {
      throw new Error(`“${name}: ${value}” is not known`);
    }
  }
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(text);
  const rules = [...sheet.cssRules];
  if (rules.length === 0) throw new Error('There is no rule, such as .text { color: red }');

  const animated = new Set(
    rules
      .filter((rule) => rule instanceof CSSKeyframesRule)
      .flatMap((rule) => [...rule.cssRules] as CSSKeyframeRule[])
      .flatMap(({ style }) => [...style]),
  );
  const win = (rule: CSSRule) => {
    if (rule instanceof CSSStyleRule) {
      for (const name of [...rule.style]) {
        if (animated.has(name)) continue;
        rule.style.setProperty(name, rule.style.getPropertyValue(name), 'important');
      }
    }
    if ('cssRules' in rule && !(rule instanceof CSSKeyframesRule)) {
      for (const inner of (rule as Group).cssRules) win(inner);
    }
  };
  rules.forEach(win);

  const isGlobal = (rule: CSSRule) =>
    rule instanceof CSSKeyframesRule || rule instanceof CSSFontFaceRule;
  const written = (rules: CSSRule[]) => rules.map(({ cssText }) => cssText).join('\n');
  return `${written(rules.filter(isGlobal))}
@scope {
${written(rules.filter((rule) => !isGlobal(rule)))}
}`;
}
