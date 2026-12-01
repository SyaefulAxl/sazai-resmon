import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const sample = JSON.parse(readFileSync(0, 'utf8'));
assert.ok(sample.sampled_at && sample.os);
assert.ok(sample.threads > 0 && Number.isFinite(sample.cpu) && sample.cpu >= 0 && sample.cpu <= 100);
assert.ok(sample.ram_total > 0 && sample.ram_used >= 0 && sample.ram_used <= sample.ram_total);
assert.ok(sample.network.interfaces.length > 0);
assert.ok(sample.network.rate?.tx >= 0 && sample.network.rate?.rx >= 0);
assert.ok(sample.volumes.some(({ total, free }) => total > 0 && free >= 0 && free <= total));
assert.ok(sample.thermal.sensors.every(({ celsius }) => celsius > 0 && celsius <= 150));
console.log(`CPU, RAM, live network counters and storage OK; ${sample.thermal.sensors.length} thermal sensors visible`);
