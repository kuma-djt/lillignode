// What changed from one text to another, a line at a time: [sign, words, line number], the sign " ", "-" or "+",
// with two unchanged lines before and after.
export function lineDiff(a, b) {
  const both = a.endsWith("\n") && b.endsWith("\n"), x = (both ? a.slice(0, -1) : a).split("\n"), y = (both ? b.slice(0, -1) : b).split("\n");
  let s = 0;
  while (s < x.length && s < y.length && x[s] === y[s]) s++;
  let ex = x.length, ey = y.length;
  while (ex > s && ey > s && x[ex - 1] === y[ey - 1]) { ex--; ey--; }
  const X = x.slice(s, ex), Y = y.slice(s, ey), out = [];
  for (let i = Math.max(0, s - 2); i < s; i++) out.push([" ", x[i], i + 1]);
  // Too much to compare line by line: all of the old, then all of the new.
  if (X.length * Y.length > 250000) { X.forEach((l, i) => out.push(["-", l, s + i + 1])); Y.forEach((l) => out.push(["+", l])); } else {
    const L = Array.from({ length: X.length + 1 }, () => new Uint32Array(Y.length + 1));
    for (let i = X.length - 1; i >= 0; i--) for (let j = Y.length - 1; j >= 0; j--) L[i][j] = X[i] === Y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
    let i = 0, j = 0;
    while (i < X.length || j < Y.length) {
      if (i < X.length && j < Y.length && X[i] === Y[j]) { out.push([" ", X[i], s + i + 1]); i++; j++; }
      else if (j < Y.length && (i >= X.length || L[i][j + 1] > L[i + 1][j])) { out.push(["+", Y[j]]); j++; }
      else { out.push(["-", X[i], s + i + 1]); i++; }
    }
  }
  for (let i = ex; i < Math.min(x.length, ex + 2); i++) out.push([" ", x[i], i + 1]);
  return out;
}
