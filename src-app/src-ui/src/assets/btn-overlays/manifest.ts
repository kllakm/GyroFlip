import type { ControllerKey } from '../../types';

import ov_lt from './lt.png';
import ov_rt from './rt.png';
import ov_lb from './lb.png';
import ov_rb from './rb.png';
import ov_lm from './lm.png';
import ov_rm from './rm.png';
import ov_l3 from './l3.png';
import ov_up from './up.png';
import ov_left from './left.png';
import ov_right from './right.png';
import ov_down from './down.png';
import ov_r3 from './r3.png';
import ov_x from './x.png';
import ov_y from './y.png';
import ov_b from './b.png';
import ov_a from './a.png';
import ov_z from './z.png';
import ov_c from './c.png';
import ov_m1 from './m1.png';
import ov_m2 from './m2.png';
import ov_m3 from './m3.png';
import ov_m4 from './m4.png';

import base_a from './a-base.png';
import base_b from './b-base.png';
import base_x from './x-base.png';
import base_y from './y-base.png';
import base_lb from './lb-base.png';
import base_rb from './rb-base.png';
import base_lt from './lt-base.png';
import base_rt from './rt-base.png';
import base_l3 from './l3-base.png';
import base_r3 from './r3-base.png';
import base_up from './up-base.png';
import base_down from './down-base.png';
import base_left from './left-base.png';
import base_right from './right-base.png';

export interface ButtonOverlay {
  key: ControllerKey;
  src: string;
  left: number;
  top: number;
  width: number;
  height: number;
}

export const BTN_OVERLAYS: ButtonOverlay[] = [
  { key: 'lt', src: ov_lt, left: 26.15, top: 3.36, width: 4.2, height: 7.76 },
  { key: 'rt', src: ov_rt, left: 70, top: 3.36, width: 4.1, height: 7.76 },
  { key: 'lb', src: ov_lb, left: 26.45, top: 10.72, width: 8, height: 4.72 },
  { key: 'rb', src: ov_rb, left: 65.95, top: 10.72, width: 8, height: 4.72 },
  { key: 'lm', src: ov_lm, left: 39.85, top: 10, width: 4.75, height: 5.92 },
  { key: 'rm', src: ov_rm, left: 55.95, top: 10, width: 4.8, height: 5.92 },
  { key: 'l3', src: ov_l3, left: 12.15, top: 16.8, width: 3.65, height: 5.44 },
  { key: 'up', src: ov_up, left: 12.2, top: 28, width: 3.55, height: 5.68 },
  { key: 'left', src: ov_left, left: 12.2, top: 39.44, width: 3.55, height: 5.68 },
  { key: 'right', src: ov_right, left: 12.2, top: 50.88, width: 3.55, height: 5.6 },
  { key: 'down', src: ov_down, left: 12.2, top: 62.24, width: 3.55, height: 5.68 },
  { key: 'r3', src: ov_r3, left: 12.15, top: 73.68, width: 3.65, height: 5.44 },
  { key: 'x', src: ov_x, left: 84.3, top: 16.64, width: 3.55, height: 5.68 },
  { key: 'y', src: ov_y, left: 84.3, top: 28, width: 3.55, height: 5.68 },
  { key: 'b', src: ov_b, left: 84.3, top: 39.44, width: 3.55, height: 5.68 },
  { key: 'a', src: ov_a, left: 84.3, top: 50.88, width: 3.55, height: 5.6 },
  { key: 'z', src: ov_z, left: 84.3, top: 62.16, width: 3.55, height: 5.76 },
  { key: 'c', src: ov_c, left: 84.3, top: 73.6, width: 3.55, height: 5.76 },
  { key: 'm1', src: ov_m1, left: 56.2, top: 82.16, width: 4.8, height: 5.92 },
  { key: 'm2', src: ov_m2, left: 40.1, top: 82.16, width: 4.8, height: 5.92 },
  { key: 'm3', src: ov_m3, left: 63.45, top: 89.6, width: 4.75, height: 5.92 },
  { key: 'm4', src: ov_m4, left: 34.8, top: 89.84, width: 4.8, height: 5.84 },
];

export const REMAP_ICONS: Partial<Record<ControllerKey, { base: string; active: string }>> = {
  a: { base: base_a, active: ov_a },
  b: { base: base_b, active: ov_b },
  x: { base: base_x, active: ov_x },
  y: { base: base_y, active: ov_y },
  lb: { base: base_lb, active: ov_lb },
  rb: { base: base_rb, active: ov_rb },
  lt: { base: base_lt, active: ov_lt },
  rt: { base: base_rt, active: ov_rt },
  l3: { base: base_l3, active: ov_l3 },
  r3: { base: base_r3, active: ov_r3 },
  up: { base: base_up, active: ov_up },
  down: { base: base_down, active: ov_down },
  left: { base: base_left, active: ov_left },
  right: { base: base_right, active: ov_right },
};
