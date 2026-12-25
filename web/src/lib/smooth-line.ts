type Point = { x: number; y: number };

/** the path of a curve through every point, evenly spaced, that never goes past the values it joins */
export function smoothLine(points: Point[]) {
  const steps = points.slice(1).map(({ y }, index) => y - points[index].y);
  const slopes = points.map((_, index) => {
    const before = steps[index - 1] ?? steps[index] ?? 0;
    const after = steps[index] ?? before;
    return before * after > 0 ? (2 * before * after) / (before + after) : 0;
  });

  return points
    .map(({ x, y }, index) => {
      if (index === 0) return `M${x},${y}`;
      const from = points[index - 1];
      const third = (x - from.x) / 3;
      return `C${from.x + third},${from.y + slopes[index - 1] / 3} ${x - third},${y - slopes[index] / 3} ${x},${y}`;
    })
    .join("");
}
