export type Tile<T> = { item: T; x: number; y: number; width: number; height: number };

/** a tile for each item, in their order and as square as they get, placed in percent of a map that is `ratio` times wider than high */
export function tilesOf<T>(items: T[], weigh: (item: T) => number, ratio: number): Tile<T>[] {
  const total = items.reduce((sum, item) => sum + weigh(item), 0);
  const tiles: Tile<T>[] = [];
  let left = items
    .filter((item) => weigh(item) > 0)
    .map((item) => ({ item, area: (weigh(item) / total) * ratio * 100 * 100 }));
  let [x, y, width, height] = [0, 0, ratio * 100, 100];

  while (left.length > 0) {
    const side = Math.min(width, height);
    let count = 1;
    while (
      count < left.length &&
      worst(left.slice(0, count + 1), side) <= worst(left.slice(0, count), side)
    ) {
      count += 1;
    }
    const row = left.slice(0, count);
    left = left.slice(count);
    const depth = row.reduce((sum, { area }) => sum + area, 0) / side;
    let along = 0;
    for (const { item, area } of row) {
      const length = area / depth;
      tiles.push(
        width >= height
          ? { item, x: x / ratio, y: y + along, width: depth / ratio, height: length }
          : { item, x: (x + along) / ratio, y, width: length / ratio, height: depth },
      );
      along += length;
    }
    if (width >= height) [x, width] = [x + depth, width - depth];
    else [y, height] = [y + depth, height - depth];
  }
  return tiles;
}

/** how far from a square the least square tile of a row is */
function worst(row: { area: number }[], side: number) {
  const sum = row.reduce((sum, { area }) => sum + area, 0);
  return Math.max(
    ...row.map(({ area }) =>
      Math.max((side * side * area) / (sum * sum), (sum * sum) / (side * side * area)),
    ),
  );
}
