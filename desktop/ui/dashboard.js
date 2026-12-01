const labels = {
  subtitle: ['Pemantau desktop · pemakaian internet · baterai · cuaca · sistem', 'Desktop monitor · internet usage · battery · weather · system'],
  bar: ['Bar', 'Bar'],
  tray: ['Tray', 'Tray'],
  panel: ['Panel', 'Panel'],
  'menu-bar': ['Bar menu', 'Menu bar'],
  dashboard: ['Dashboard', 'Dashboard'],
  history: ['Riwayat (CSV)', 'History (CSV)'],
  settings: ['Pengaturan', 'Settings'],
  hide: ['Sembunyikan', 'Hide'],
  close: ['Tutup', 'Close'],
  battery: ['⚡ BATERAI', '⚡ BATTERY'],
  power: ['DAYA SAAT INI', 'POWER NOW'],
  remaining: ['SISA DAYA', 'REMAINING'],
  rate: ['Laju', 'Rate'],
  voltage: ['Tegangan', 'Voltage'],
  energy: ['Energi', 'Energy'],
  health: ['Kesehatan', 'Health'],
  design: ['desain', 'design'],
  cycles: ['siklus', 'cycles'],
  'battery-none': ['Baterai tidak terdeteksi', 'No battery detected'],
  charging: ['Mengisi daya', 'Charging'],
  discharging: ['Menggunakan baterai', 'On battery'],
  full: ['Penuh (AC tersambung)', 'Full (AC connected)'],
  plugged: ['AC tersambung', 'AC connected'],
  unknown: ['Tidak diketahui', 'Unknown'],
  estimate: ['Estimasi', 'Estimate'],
  'full-in': ['Penuh dalam', 'Full in'],
  'time-left': ['Estimasi menyala', 'On-battery estimate'],
  weather: ['☂ CUACA', '☂ WEATHER'],
  feels: ['Terasa seperti', 'Feels like'],
  humidity: ['Kelembapan', 'Humidity'],
  wind: ['Angin', 'Wind'],
  today: ['Hari ini', 'Today'],
  reload: ['↻ Muat ulang', '↻ Reload'],
  loading: ['Memuat…', 'Loading…'],
  updated: ['Diperbarui', 'Updated'],
  'weather-offline': ['Cuaca tidak tersedia', 'Weather unavailable'],
  cached: ['Tersimpan', 'Cached'],
  clear: ['Cerah', 'Clear'],
  'partly-cloudy': ['Berawan sebagian', 'Partly cloudy'],
  cloudy: ['Mendung', 'Overcast'],
  fog: ['Berkabut', 'Fog'],
  drizzle: ['Gerimis', 'Drizzle'],
  rain: ['Hujan', 'Rain'],
  snow: ['Salju', 'Snow'],
  showers: ['Hujan lokal', 'Rain showers'],
  thunder: ['Badai petir', 'Thunderstorm'],
  temperature: ['♨ SUHU', '♨ TEMPERATURE'],
  'no-cpu-sensor': ['Sensor CPU tidak tersedia', 'CPU sensor unavailable'],
  'no-sensors': ['Tidak ada sensor suhu yang terbaca', 'No readable temperature sensors'],
  average: ['Rerata sensor', 'Sensor average'],
  fans: ['Kipas', 'Fans'],
  'cpu-power': ['Daya CPU', 'CPU power'],
  'thermal-state': ['Status termal macOS', 'macOS thermal state'],
  nominal: ['Normal', 'Nominal'],
  fair: ['Hangat', 'Fair'],
  serious: ['Tinggi', 'Serious'],
  critical: ['Kritis', 'Critical'],
  internet: ['◎ INTERNET — PEMAKAIAN REAL-TIME', '◎ INTERNET — REAL-TIME USAGE'],
  upload: ['TX · UNGGAH (UPLOAD)', 'TX · UPLOAD'],
  download: ['RX · UNDUH (DOWNLOAD)', 'RX · DOWNLOAD'],
  adapter: ['Adaptor', 'Adapter'],
  'route-adapter': ['Adaptor rute default', 'Default-route adapter'],
  ip: ['IP publik', 'Public IP'],
  session: ['Sesi ini', 'Session'],
  peak: ['Puncak', 'Peak'],
  'adapter-total': ['Total penghitung adaptor', 'Adapter counter total'],
  'network-chart': ['Grafik 3 menit · biru ↑ unggah · hijau ↓ unduh', 'Last 3 min · blue ↑ upload · green ↓ download'],
  'temperature-chart': ['Suhu CPU · 60 menit terakhir', 'CPU temperature · last 60 min'],
  system: ['▣ SISTEM', '▣ SYSTEM'],
  uptime: ['Aktif', 'Up'],
  free: ['bebas', 'free'],
  storage: ['▤ PENYIMPANAN', '▤ STORAGE'],
  disk: ['Aktivitas disk', 'Disk activity'],
  read: ['baca', 'read'],
  write: ['tulis', 'write'],
  'shared-memory': ['Memori bersama', 'Shared memory'],
  'not-detected': ['tidak terdeteksi', 'not detected'],
  cores: ['inti', 'cores'],
  threads: ['utas', 'threads'],
  processes: ['PROSES TERATAS', 'TOP PROCESSES'],
  language: ['Bahasa', 'Language'],
  theme: ['Tema', 'Theme'],
  'pin-bar': ['Bar selalu di atas', 'Keep bar on top'],
  autostart: ['Jalankan saat masuk', 'Launch at login'],
  'network-location': ['Tampilkan IP publik/ISP dan gunakan kota perkiraan', 'Show public IP/ISP and use an approximate city'],
  'network-privacy': ['Lokasi jaringan menggunakan ipwho.is. Kota yang dipilih manual tetap diutamakan; cuaca dari Open-Meteo.', 'Network location uses ipwho.is. A manually selected city takes priority; weather comes from Open-Meteo.'],
  city: ['Cari kota untuk cuaca', 'Find a weather city'],
  find: ['Cari', 'Search'],
  'reset-city': ['Gunakan lokasi otomatis/default', 'Use automatic/default location'],
  'no-city': ['Kota tidak ditemukan.', 'No city found.'],
  'selected-city': ['Lokasi cuaca', 'Weather location'],
  'auto-city': ['Otomatis / Sukajadi, Bandung', 'Automatic / Sukajadi, Bandung'],
  problem: ['Tindakan gagal', 'Action failed'],
  'history-error': ['Riwayat gagal ditulis.', 'Could not write history.'],
  'desktop-only': ['Buka aplikasi SAZAI Resource Monitor untuk melihat data dari perangkat ini.', 'Open the SAZAI Resource Monitor desktop app to see data from this device.'],
};

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];
const values = new Map();
for (const node of $$('[data-value]')) {
  const key = node.dataset.value;
  if (!values.has(key)) values.set(key, []);
  values.get(key).push(node);
}
const prefsDialog = $('#settings');
const invoke = window.__TAURI__?.core.invoke;
const isMac = /Macintosh/.test(navigator.userAgent);
const numberFormats = new Map();
let language = 'id';
let data;
let messageTimer;

function t(key) {
  if (key === 'panel' && isMac) key = 'menu-bar';
  return labels[key]?.[language === 'en' ? 1 : 0] ?? key;
}

function translate() {
  document.documentElement.lang = language;
  for (const node of $$('[data-t]')) node.textContent = t(node.dataset.t);
  for (const node of $$('[data-label]')) node.setAttribute('aria-label', t(node.dataset.label));
}

function value(key, text) {
  for (const node of values.get(key) ?? []) node.textContent = text;
}

function number(input, digits = 0) {
  const key = `${language}-${digits}`;
  if (!numberFormats.has(key)) {
    numberFormats.set(key, new Intl.NumberFormat(language, { maximumFractionDigits: digits }));
  }
  return numberFormats.get(key).format(input);
}

const format = (input, unit, digits = 0) => Number.isFinite(input) ? `${number(input, digits)}${unit}` : '—';

function bytes(input, rate = false) {
  if (!Number.isFinite(input)) return '—';
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'];
  const index = Math.min(units.length - 1, Math.max(0, Math.floor(Math.log2(Math.max(input, 1)) / 10)));
  return `${number(input / 1024 ** index, index ? 1 : 0)} ${units[index]}${rate ? '/s' : ''}`;
}

function duration(seconds) {
  if (!Number.isFinite(seconds)) return '—';
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  return `${hours ? `${hours} h ` : ''}${minutes % 60} min`;
}

function checkMeter(node, pct) {
  node.value = pct ?? 0;
  node.classList.toggle('warm', pct >= 70 && pct < 90);
  node.classList.toggle('hot', pct >= 90);
  if (pct == null) node.setAttribute('aria-valuetext', '—');
  else node.removeAttribute('aria-valuetext');
}

function meter(key, pct) {
  checkMeter($(`[data-meter="${key}"]`), pct);
}

function setList(key, rows) {
  const root = $(`[data-list="${key}"]`);
  const rendered = JSON.stringify(rows);
  if (root.dataset.rendered === rendered) return;
  root.dataset.rendered = rendered;
  const scroll = root.scrollTop;
  root.replaceChildren(...rows.map(([a, b]) => {
    const li = document.createElement('li');
    const name = document.createElement('span');
    name.textContent = a;
    li.append(name);
    if (b) {
      const amount = document.createElement('span');
      amount.textContent = b;
      li.append(amount);
    }
    return li;
  }));
  root.scrollTop = scroll;
}

function updateVolumes(volumes) {
  const root = $('[data-list="volumes"]');
  const rendered = JSON.stringify([language, volumes]);
  if (root.dataset.rendered === rendered) return;
  root.dataset.rendered = rendered;
  root.replaceChildren(...volumes.map((volume) => {
    const row = document.createElement('div');
    const title = document.createElement('h3');
    title.textContent = volume.name === volume.mount ? volume.mount : `${volume.name} · ${volume.mount}`;
    const usage = document.createElement('small');
    usage.textContent = `${bytes(volume.free)} / ${bytes(volume.total)} ${t('free')}`;
    const progress = document.createElement('progress');
    progress.max = 100;
    progress.setAttribute('aria-label', title.textContent);
    checkMeter(progress, 100 * (1 - volume.free / volume.total));
    row.append(title, usage, progress);
    return row;
  }));
}

function renderBattery(battery) {
  value('battery-status', t(battery?.status ?? 'battery-none'));
  value('battery-percent', format(battery?.percent, '%'));
  const watts = `${battery?.watts > 0 ? '+' : ''}${format(battery?.watts, ' W', 1)}`;
  value('watts', watts);
  value('battery-rate', Number.isFinite(battery?.watts) ? format(battery.watts * 1000, ' mW') : '—');
  value('voltage', format(battery?.volts, ' V', 2));
  value('energy', battery?.energy_mwh != null ? `${format(battery.energy_mwh, ' mWh')} / ${format(battery.full_mwh, ' mWh')}` : '—');
  const health = [
    format(battery?.health, '%', 1),
    battery?.design_mwh != null ? `${t('design')}: ${format(battery.design_mwh, ' mWh')}` : '',
    battery?.cycles != null ? `${number(battery.cycles)} ${t('cycles')}` : '',
  ];
  value('health', health.filter(Boolean).join(' · '));
  const estimate = battery?.status === 'charging' ? 'full-in' : battery?.status === 'discharging' ? 'time-left' : 'estimate';
  value('estimate', `${t(estimate)}: ${duration(battery?.remaining_seconds)}`);
  meter('battery', battery?.percent);
}

function renderSystem(frame) {
  const ram = frame.ram_total ? 100 * frame.ram_used / frame.ram_total : null;
  value('cpu', format(frame.cpu, '%'));
  value('ram', ram == null ? '—' : `${format(ram, '%')} · ${bytes(frame.ram_used)} / ${bytes(frame.ram_total)}`);
  value('ram-pct', format(ram, '%'));
  meter('cpu', frame.cpu);
  meter('ram', ram);
  value('uptime', `${t('uptime')}: ${duration(frame.uptime)}`);
  const root = frame.volumes.find((volume) => volume.mount === '/');
  value('root', root ? `/ · ${bytes(root.free)} ${t('free')}` : '/ · —');
  value('machine', frame.hardware.model ?? frame.host ?? '—');
  value('os', frame.os);
  value('processor', frame.cpu_brand || '—');
  value('cpu-layout', frame.threads ? `${frame.cores ?? '—'} ${t('cores')} · ${frame.threads} ${t('threads')}` : '');
  const controllers = (key, title) => frame.hardware[key].length
    ? frame.hardware[key].map((item) => [`${title} · ${item.name}`, item.detail ?? (item.shared_memory ? t('shared-memory') : '')])
    : [[`${title}: ${t('not-detected')}`]];
  setList('hardware', [...controllers('gpus', 'GPU'), ...controllers('npus', 'NPU')]);
  setList('top-cpu', frame.top_cpu.length ? frame.top_cpu.map((proc) => [proc.name, format(proc.cpu, '%', 1)]) : [['—']]);
  setList('top-ram', frame.top_ram.length ? frame.top_ram.map((proc) => [proc.name, bytes(proc.ram)]) : [['—']]);
  value('disk-rate', `${t('disk')}: ${t('read')} ${bytes(frame.disk_rate?.rx, true)} · ${t('write')} ${bytes(frame.disk_rate?.tx, true)}`);
  updateVolumes(frame.volumes);
}

function renderTemperature(thermal) {
  value('temp', format(thermal.cpu_celsius, ' °C', 1));
  value('sensor-name', thermal.cpu_sensor ?? t('no-cpu-sensor'));
  for (const node of values.get('temp')) {
    node.classList.toggle('warm', thermal.cpu_celsius >= 70 && thermal.cpu_celsius < 85);
    node.classList.toggle('hot', thermal.cpu_celsius >= 85);
  }
  value('thermal-stat', thermal.sensors.length ?
    `${t('average')}: ${format(thermal.average, ' °C', 1)} · ${number(thermal.min, 1)}–${format(thermal.max, ' °C', 1)}`
    : t('no-sensors'));
  setList('sensors', thermal.sensors.map((sensor) => [sensor.name, format(sensor.celsius, ' °C', 1)]));
  const aux = [
    thermal.fans_rpm.length ? `${t('fans')}: ${thermal.fans_rpm.map((rpm) => format(rpm, ' RPM')).join(', ')}` : '',
    thermal.cpu_watts != null ? `${t('cpu-power')}: ${format(thermal.cpu_watts, ' W', 1)}` : '',
    thermal.state ? `${t('thermal-state')}: ${t(thermal.state)}` : '',
  ];
  value('thermal-aux', aux.filter(Boolean).join(' · '));
}

function weatherCode(code) {
  if (code === 0) return 'clear';
  if (code <= 2) return 'partly-cloudy';
  if (code === 3) return 'cloudy';
  if (code <= 48) return 'fog';
  if (code <= 57) return 'drizzle';
  if (code <= 67) return 'rain';
  if (code <= 77 || code === 85 || code === 86) return 'snow';
  if (code <= 82) return 'showers';
  return 'thunder';
}

function renderWeather() {
  const { weather, preferences, weather_loading: loading } = data;
  const forecast = weather.forecast;
  const current = forecast?.current;
  value('location', forecast?.place.label ?? preferences.city?.label ?? 'Sukajadi, Bandung');
  value('condition', current ? t(weatherCode(current.weather_code)) : t(loading ? 'loading' : 'weather-offline'));
  value('weather-degrees', format(current?.temperature_2m, ' °C'));
  value('feels', format(current?.apparent_temperature, ' °C'));
  value('humidity', format(current?.relative_humidity_2m, '%'));
  value('wind', format(current?.wind_speed_10m, ' km/h', 1));
  value('low-high', `${format(forecast?.low, '°')} / ${format(forecast?.high, '°')}`);
  value('weather-time', forecast
    ? `${t(weather.offline ? 'cached' : 'updated')}: ${new Date(forecast.updated).toLocaleTimeString(language, { hour: '2-digit', minute: '2-digit' })}`
    : '');
  value('ip', preferences.network_location ? weather.public_ip ?? '—' : '—');
  value('isp', preferences.network_location ? weather.isp ?? '—' : '—');
  $('[data-reload]').disabled = loading;
}

function renderNetwork(network) {
  value('adapter', `${t(network.physical ? 'adapter' : 'route-adapter')}: ${network.interfaces.join(' · ') || '—'}`);
  value('tx', `↑ ${bytes(network.rate?.tx, true)}`);
  value('rx', `↓ ${bytes(network.rate?.rx, true)}`);
  const pair = (v, rate) => network.interfaces.length ? `↑ ${bytes(v.tx, rate)} · ↓ ${bytes(v.rx, rate)}` : '—';
  value('session', pair(network.session, false));
  value('peak', pair(network.peak, true));
  value('adapter-total', pair(network.total, false));
}

function chart(id, series, capacity, min, max) {
  const canvas = $(id);
  const { clientWidth: width, clientHeight: height } = canvas;
  if (!width || !height) return;
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(height * ratio);
  const ctx = canvas.getContext('2d');
  ctx.scale(ratio, ratio);
  const css = getComputedStyle(canvas);
  ctx.strokeStyle = css.getPropertyValue('--border').trim();
  ctx.beginPath();
  for (let i = 1; i < 4; i += 1) {
    ctx.moveTo(0, height * i / 4);
    ctx.lineTo(width, height * i / 4);
  }
  ctx.stroke();
  const step = (width - 8) / (capacity - 1);
  for (const { points, color } of series) {
    ctx.strokeStyle = ctx.fillStyle = css.getPropertyValue(color).trim();
    ctx.lineWidth = 1.6;
    let previous;
    ctx.beginPath();
    points.forEach((point, i) => {
      if (!Number.isFinite(point)) {
        previous = undefined;
        return;
      }
      const x = 4 + (capacity - points.length + i) * step;
      const y = 4 + (1 - Math.min(1, Math.max(0, (point - min) / (max - min)))) * (height - 8);
      if (previous === undefined) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
      ctx.fillRect(x - .6, y - .6, 1.2, 1.2);
      previous = point;
    });
    ctx.stroke();
  }
}

function charts(frame) {
  const history = frame.network.history;
  chart('#network-chart', [
    { points: history.map((point) => point?.rx), color: '--green' },
    { points: history.map((point) => point?.tx), color: '--cyan' },
  ], 180, 0, Math.max(1024, ...history.flatMap((point) => point ? [point.rx, point.tx] : [])));
  const temps = frame.thermal_history.filter(Number.isFinite);
  const min = Math.min(35, ...temps);
  const max = Math.max(90, ...temps);
  chart('#temperature-chart', [{ points: frame.thermal_history, color: '--coral' }], 120, min, max);
}

function render() {
  const { frame, preferences: prefs } = data;
  if (language !== prefs.language) {
    language = prefs.language;
    translate();
  }
  document.documentElement.dataset.theme = prefs.theme;
  $('#full').hidden = prefs.mode !== 'full';
  $('#compact').hidden = prefs.mode !== 'bar';
  $('#summary').hidden = !['tray', 'panel'].includes(prefs.mode);
  value('clock', new Date().toLocaleTimeString(language, { hour: '2-digit', minute: '2-digit', second: '2-digit' }));
  renderBattery(frame.battery);
  renderSystem(frame);
  renderTemperature(frame.thermal);
  renderNetwork(frame.network);
  renderWeather();
  charts(frame);
  for (const button of $$('[data-history]')) button.title = data.history_error ? t('history-error') : '';
  $('#language').value = prefs.language;
  $('#theme').value = prefs.theme;
  $('#pin-bar').checked = prefs.keep_bar_on_top;
  $('#autostart').checked = data.autostart;
  $('#network-location').checked = prefs.network_location;
  value('selected-city', `${t('selected-city')}: ${prefs.city?.label ?? t('auto-city')}`);
}

async function read() {
  data = await invoke('snapshot');
  render();
}

function notice(message, temporary = true) {
  clearTimeout(messageTimer);
  const node = prefsDialog.open ? $('#settings-error') : $('#message');
  node.hidden = false;
  node.textContent = message;
  if (temporary) messageTimer = setTimeout(() => { node.hidden = true; }, 5500);
}

async function action(command, args) {
  try {
    const result = await invoke(command, args);
    await read();
    return result;
  } catch (error) {
    notice(`${t('problem')}: ${String(error)}`);
    return undefined;
  }
}

function setPreferences(changes) {
  return action('set_preferences', { changes });
}

translate();
if (invoke) {
  for (const button of $$('[data-mode]')) button.addEventListener('click', () => action('set_mode', { mode: button.dataset.mode }));
  for (const button of $$('[data-open-settings]')) button.addEventListener('click', () => prefsDialog.showModal());
  for (const button of $$('[data-history]')) button.addEventListener('click', () => action('open_history'));
  for (const button of $$('[data-hide]')) button.addEventListener('click', () => action('hide_to_tray'));
  $('[data-close-settings]').addEventListener('click', () => prefsDialog.close());
  $('[data-reload]').addEventListener('click', () => action('refresh_weather'));
  $('#language').addEventListener('change', (event) => setPreferences({ language: event.target.value }));
  $('#theme').addEventListener('change', (event) => setPreferences({ theme: event.target.value }));
  $('#pin-bar').addEventListener('change', (event) => setPreferences({ keep_bar_on_top: event.target.checked }));
  $('#network-location').addEventListener('change', (event) => setPreferences({ network_location: event.target.checked }));
  $('#autostart').addEventListener('change', (event) => action('set_autostart', { enabled: event.target.checked }));
  $('#reset-city').addEventListener('click', () => setPreferences({ clear_city: true }));
  $('#search-city').addEventListener('submit', async (event) => {
    event.preventDefault();
    const button = $('#search-city button');
    const root = $('#city-results');
    button.disabled = true;
    root.textContent = t('loading');
    const places = await action('search_city', { query: $('#city-query').value, language });
    button.disabled = false;
    root.textContent = places ? t('no-city') : '';
    if (places?.length) {
      root.replaceChildren(...places.map((city) => {
        const option = document.createElement('button');
        option.textContent = city.label;
        option.addEventListener('click', async () => {
          await setPreferences({ city });
          if (data.preferences.city?.label === city.label) root.replaceChildren();
        });
        return option;
      }));
    }
  });
  const poll = async () => {
    try {
      await read();
    } catch (error) {
      if (!data) notice(`${t('problem')}: ${String(error)}`);
    } finally {
      setTimeout(poll, 1000);
    }
  };
  poll();
} else {
  notice(t('desktop-only'), false);
}
