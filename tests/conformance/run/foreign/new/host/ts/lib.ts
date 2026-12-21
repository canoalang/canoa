export class Point {
  x: number;
  y: number;
  constructor(x: number, y: number = 0) { this.x = x; this.y = y; }
  sum(): number { return this.x + this.y; }
}
