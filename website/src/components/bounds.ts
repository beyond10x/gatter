/**
 * The extent of a drawing, so that its `viewBox` holds every element. A text's width is estimated
 * from its characters at CHAR px each (the SVG text is monospace at 11 px, 0.6 em a character);
 * `gatter-docs verify-build` checks the built pages with the same estimate.
 */
export const CHAR = 6.6;
/** How far a text reaches above its baseline and below it. */
export const ASCENT = 11;
export const DESCENT = 3;
/** The space kept around the drawing. */
export const FRAME = 16;

export class Bounds {
  minX = Infinity;
  minY = Infinity;
  maxX = -Infinity;
  maxY = -Infinity;

  point(x: number, y: number): this {
    this.minX = Math.min(this.minX, x);
    this.minY = Math.min(this.minY, y);
    this.maxX = Math.max(this.maxX, x);
    this.maxY = Math.max(this.maxY, y);
    return this;
  }

  rect(x: number, y: number, width: number, height: number): this {
    return this.point(x, y).point(x + width, y + height);
  }

  /** A text of `length` characters at (x, y), its baseline, anchored at its start or its end. */
  text(x: number, y: number, length: number, anchor: 'start' | 'end' = 'start'): this {
    const width = length * CHAR;
    const left = anchor === 'end' ? x - width : x;
    return this.point(left, y - ASCENT).point(left + width, y + DESCENT);
  }

  /** The view box with FRAME around the drawing: x, y, width, height. */
  box(): {x: number; y: number; width: number; height: number} {
    const x = Math.floor(this.minX - FRAME);
    const y = Math.floor(this.minY - FRAME);
    return {x, y, width: Math.ceil(this.maxX + FRAME) - x, height: Math.ceil(this.maxY + FRAME) - y};
  }
}

/** The props of an SVG that scales to its container and shows exactly `box`. */
export function fitted(box: {x: number; y: number; width: number; height: number}) {
  return {
    width: box.width,
    height: box.height,
    viewBox: `${box.x} ${box.y} ${box.width} ${box.height}`,
    style: {width: '100%', height: 'auto', maxWidth: `${box.width}px`},
  };
}
