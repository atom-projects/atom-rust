(() => {
  const BACKENDS = [
    { key: 'php', name: 'PHP' },
    { key: 'rust', name: 'Rust' },
  ];
  const PAGES = {
    status: ['Status check', 'The smallest answer the backend gives: is the hotel open? It shows the basic cost of any request.'],
    bootstrap: ['Site settings', 'The settings that every page of the website loads first.'],
    articles: ['News list', 'The list of news articles on the start page. It reads several tables in the database.'],
    article: ['One news article', 'One full news article with its author.'],
    rules: ['Hotel rules', 'All hotel rules, grouped by category.'],
    'online-count': ['Online counter', 'How many players are in the hotel right now.'],
  };
  const SVG = 'http://www.w3.org/2000/svg';
  const whole = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });
  const one = new Intl.NumberFormat('en-US', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const int = (value) => whole.format(value);
  const ms = (value) => (value < 10 ? one.format(value) : whole.format(value)) + ' ms';
  const times = (value) => (value < 10 ? one.format(value) : whole.format(value)) + '×';
  const $ = (id) => document.getElementById(id);

  const state = { endpoint: 'articles', level: 2, stat: 50 };
  let data;
  let runs = {};

  function el(tag, attrs = {}, parent, text) {
    const node = document.createElementNS(SVG, tag);
    for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
    if (text !== undefined) node.textContent = text;
    if (parent) parent.appendChild(node);
    return node;
  }

  function html(tag, className, parent, text) {
    const node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined) node.textContent = text;
    if (parent) parent.appendChild(node);
    return node;
  }

  const run = (endpoint, backend, level) => runs[endpoint][backend][level];
  const failed = (result) => result.bad_status + result.socket_errors + result.timeouts;
  const clean = (result) => failed(result) < result.requests * 0.01;
  const wait = (result, percent) => result.percentiles_ms[percent - 1];

  function best(endpoint, backend) {
    const candidates = data.levels.map((_, level) => run(endpoint, backend, level)).filter(clean);
    return candidates.reduce((top, result) => (result.rps > top.rps ? result : top), candidates[0]);
  }

  function niceTicks(max) {
    const rough = max / 4;
    const power = 10 ** Math.floor(Math.log10(rough));
    const step = [1, 2, 2.5, 5, 10].map((factor) => factor * power).find((candidate) => candidate >= rough);
    const ticks = [];
    for (let value = 0; value < max + step * 0.999; value += step) ticks.push(Number(value.toPrecision(10)));
    return ticks;
  }

  const tooltip = $('tooltip');
  function showTip(title, rows, x, y) {
    tooltip.replaceChildren();
    html('div', 'tip-title', tooltip, title);
    for (const row of rows) {
      const line = html('div', 'tip-row', tooltip);
      const key = html('span', 'tip-key', line);
      key.style.background = `var(--${row.key})`;
      html('span', 'tip-value', line, row.value);
      html('span', 'tip-name', line, row.name);
    }
    tooltip.hidden = false;
    const box = tooltip.getBoundingClientRect();
    tooltip.style.left = Math.max(8, Math.min(x + 14, innerWidth - box.width - 8)) + 'px';
    tooltip.style.top = Math.max(8, y - box.height - 14) + 'px';
  }
  const hideTip = () => { tooltip.hidden = true; };

  function chartLegend(container) {
    const legend = html('div', 'chart-legend', container);
    for (const backend of BACKENDS) {
      const item = html('span', '', legend);
      html('span', `swatch ${backend.key}`, item);
      item.append(backend.name);
    }
  }

  function lineChart(container, config) {
    container.replaceChildren();
    chartLegend(container);
    const width = Math.max(300, container.clientWidth);
    const height = 280;
    const box = { left: 52, right: 76, top: 10, bottom: 44 };
    const plotWidth = width - box.left - box.right;
    const plotHeight = height - box.top - box.bottom;
    const count = config.labels.length;
    const ticks = niceTicks(Math.max(...config.series.flatMap((series) => series.values)));
    const top = ticks[ticks.length - 1];
    const x = (index) => box.left + (plotWidth * index) / (count - 1);
    const y = (value) => box.top + plotHeight - (plotHeight * value) / top;
    const svg = el('svg', { viewBox: `0 0 ${width} ${height}`, role: 'img', 'aria-label': config.label }, container);

    for (const tick of ticks) {
      el('line', { class: tick ? 'grid' : 'axis', x1: box.left, x2: width - box.right, y1: y(tick), y2: y(tick) }, svg);
      el('text', { x: box.left - 8, y: y(tick) + 4, 'text-anchor': 'end' }, svg, config.axis(tick));
    }
    for (const index of config.ticks) {
      el('text', { x: x(index), y: height - box.bottom + 18, 'text-anchor': 'middle' }, svg, config.labels[index]);
    }
    el('text', { x: box.left + plotWidth / 2, y: height - 6, 'text-anchor': 'middle' }, svg, config.xTitle);
    if (config.pick !== undefined) {
      el('line', { class: 'pick', x1: x(config.pick), x2: x(config.pick), y1: box.top, y2: box.top + plotHeight }, svg);
    }

    const ends = [];
    for (const series of config.series) {
      const points = series.values.map((value, index) => `${x(index)},${y(value)}`).join(' ');
      el('polyline', { class: `line ${series.key}`, points }, svg);
      if (config.dots) {
        series.values.forEach((value, index) => el('circle', { class: `dot fill-${series.key}`, cx: x(index), cy: y(value), r: 4 }, svg));
      }
      const last = series.values[count - 1];
      ends.push({ series, at: y(last), value: last });
    }
    ends.sort((a, b) => a.at - b.at);
    if (ends[1].at - ends[0].at < 30) {
      const middle = (ends[0].at + ends[1].at) / 2;
      ends[0].at = middle - 15;
      ends[1].at = middle + 15;
    }
    for (const end of ends) {
      el('text', { class: 'strong', x: width - box.right + 10, y: end.at - 1 }, svg, config.format(end.value));
      el('text', { x: width - box.right + 10, y: end.at + 13 }, svg, end.series.name);
    }

    const cross = el('line', { class: 'cross', y1: box.top, y2: box.top + plotHeight, visibility: 'hidden' }, svg);
    const marks = config.series.map((series) => el('circle', { class: `dot fill-${series.key}`, r: 5, visibility: 'hidden' }, svg));
    const hit = el('rect', { x: box.left - 12, y: box.top, width: plotWidth + 24, height: plotHeight, fill: 'transparent', tabindex: 0, 'aria-label': config.label }, svg);
    let focused = config.pick ?? 0;
    const point = (index, clientX, clientY) => {
      cross.setAttribute('x1', x(index));
      cross.setAttribute('x2', x(index));
      cross.setAttribute('visibility', 'visible');
      config.series.forEach((series, order) => {
        marks[order].setAttribute('cx', x(index));
        marks[order].setAttribute('cy', y(series.values[index]));
        marks[order].setAttribute('visibility', 'visible');
      });
      showTip(config.tip(index), config.series.map((series) => ({ key: series.key, name: series.name, value: config.format(series.values[index]) })), clientX, clientY);
    };
    const leave = () => {
      cross.setAttribute('visibility', 'hidden');
      marks.forEach((mark) => mark.setAttribute('visibility', 'hidden'));
      hideTip();
    };
    hit.addEventListener('pointermove', (event) => {
      const bounds = svg.getBoundingClientRect();
      const position = ((event.clientX - bounds.left) / bounds.width) * width;
      focused = Math.max(0, Math.min(count - 1, Math.round(((position - box.left) / plotWidth) * (count - 1))));
      point(focused, event.clientX, event.clientY);
    });
    hit.addEventListener('pointerleave', leave);
    hit.addEventListener('blur', leave);
    const fromKeys = () => {
      const bounds = svg.getBoundingClientRect();
      point(focused, bounds.left + (x(focused) / width) * bounds.width, bounds.top + 40);
    };
    hit.addEventListener('focus', fromKeys);
    hit.addEventListener('keydown', (event) => {
      if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
      event.preventDefault();
      focused = Math.max(0, Math.min(count - 1, focused + (event.key === 'ArrowRight' ? 1 : -1)));
      fromKeys();
    });
  }

  function barChart(container, rows, format, label) {
    container.replaceChildren();
    chartLegend(container);
    const width = Math.max(300, container.clientWidth);
    const labelWidth = rows.some((row) => row.label) ? Math.min(170, width * 0.34) : 0;
    const valueWidth = 92;
    const thickness = 16;
    const band = thickness * 2 + 2 + 22;
    const height = rows.length * band + 4;
    const max = Math.max(...rows.flatMap((row) => [row.php, row.rust]));
    const scale = (width - labelWidth - valueWidth) / max;
    const svg = el('svg', { viewBox: `0 0 ${width} ${height}`, role: 'img', 'aria-label': label }, container);
    el('line', { class: 'axis', x1: labelWidth, x2: labelWidth, y1: 0, y2: height - 4 }, svg);

    rows.forEach((row, index) => {
      const top = index * band + 10;
      if (row.label) {
        el('text', { class: 'strong', x: 0, y: top + 14 }, svg, row.label);
        el('text', { x: 0, y: top + 30 }, svg, row.note);
      }
      BACKENDS.forEach((backend, order) => {
        const value = row[backend.key];
        const length = Math.max(2, value * scale);
        const barTop = top + order * (thickness + 2);
        const bar = el('path', {
          class: `bar fill-${backend.key}`,
          tabindex: 0,
          'aria-label': `${row.label || label}, ${backend.name}: ${format(value)}`,
          d: `M${labelWidth},${barTop} h${Math.max(0, length - 4)} a4,4 0 0 1 4,4 v${thickness - 8} a4,4 0 0 1 -4,4 h-${Math.max(0, length - 4)} z`,
        }, svg);
        el('text', { class: 'strong', x: labelWidth + length + 8, y: barTop + 12 }, svg, format(value));
        const tip = (event) => {
          const bounds = bar.getBoundingClientRect();
          showTip(row.label || label, [{ key: backend.key, name: backend.name, value: format(value) }], event.clientX ?? bounds.right, event.clientY ?? bounds.top);
        };
        bar.addEventListener('pointermove', tip);
        bar.addEventListener('focus', tip);
        bar.addEventListener('pointerleave', hideTip);
        bar.addEventListener('blur', hideTip);
      });
    });
  }

  function tile(parent, label, headline, values) {
    const node = html('div', 'tile', parent);
    html('p', 'tile-label', node, label);
    html('p', 'tile-ratio', node, headline);
    const rows = html('div', 'tile-rows', node);
    BACKENDS.forEach((backend, order) => {
      const row = html('div', '', rows);
      const name = html('span', '', row);
      html('span', `swatch ${backend.key}`, name);
      name.append(backend.name);
      html('span', '', row, values[order]);
    });
  }

  function duration(seconds) {
    if (seconds < 90) return `${whole.format(seconds)} seconds`;
    if (seconds < 5400) return `${whole.format(seconds / 60)} minutes`;
    return `${one.format(seconds / 3600)} hours`;
  }

  function renderResults() {
    const { endpoint, level, stat } = state;
    const visitors = data.levels[level];
    const php = run(endpoint, 'php', level);
    const rust = run(endpoint, 'rust', level);
    const topPhp = best(endpoint, 'php');
    const topRust = best(endpoint, 'rust');
    const labels = data.levels.map(String);
    const everyLevel = data.levels.map((_, index) => index);
    const perLevel = (pick) => BACKENDS.map((backend) => ({ ...backend, values: everyLevel.map((index) => pick(run(endpoint, backend.key, index))) }));

    $('level-output').textContent = visitors;
    $('endpoint-note').textContent = `${PAGES[endpoint][1]} Address: ${data.endpoints[endpoint]}`;

    const tiles = $('tiles');
    tiles.replaceChildren();
    tile(tiles, `Requests per second with ${visitors} at the same moment`, `${times(rust.rps / php.rps)} more`, [int(php.rps), int(rust.rps)]);
    tile(tiles, 'Wait time of a typical request', `${times(wait(php, 50) / wait(rust, 50))} shorter`, [ms(wait(php, 50)), ms(wait(rust, 50))]);
    tile(tiles, 'Most requests per second at any crowd size', `${times(topRust.rps / topPhp.rps)} more`, [int(topPhp.rps), int(topRust.rps)]);
    tile(tiles, 'Time to answer one million requests', `${times(topRust.rps / topPhp.rps)} sooner`, [duration(1e6 / topPhp.rps), duration(1e6 / topRust.rps)]);

    lineChart($('chart-rps'), {
      label: 'Requests answered per second for each crowd size',
      labels, ticks: everyLevel, dots: true, pick: level,
      series: perLevel((result) => result.rps),
      axis: (value) => (value >= 10000 ? `${value / 1000}K` : int(value)),
      format: int,
      xTitle: 'Visitors loading at the same moment',
      tip: (index) => `${labels[index]} at the same moment`,
    });

    $('latency-title').textContent = stat === 50 ? 'Wait time of a typical request' : 'Wait time of the slowest 1 in 100 requests';
    lineChart($('chart-latency'), {
      label: 'Wait time in milliseconds for each crowd size',
      labels, ticks: everyLevel, dots: true, pick: level,
      series: perLevel((result) => wait(result, stat)),
      axis: int,
      format: ms,
      xTitle: 'Visitors loading at the same moment',
      tip: (index) => `${labels[index]} at the same moment`,
    });

    $('spread-title').textContent = `How the wait time is spread with ${visitors} at the same moment`;
    lineChart($('chart-spread'), {
      label: 'Wait time from the fastest to the slowest request',
      labels: Array.from({ length: 99 }, (_, index) => `${index + 1}`),
      ticks: [0, 24, 49, 74, 89, 98],
      series: BACKENDS.map((backend) => ({ ...backend, values: run(endpoint, backend.key, level).percentiles_ms })),
      axis: int,
      format: ms,
      xTitle: 'Out of 100 requests, this many were faster',
      tip: (index) => `${index + 1} of 100 requests were faster than`,
    });

    const table = $('table');
    table.replaceChildren();
    const head = html('tr', '', html('thead', '', table));
    ['Visitors', 'Backend', 'Requests per second', 'Typical wait', 'Slowest 1 in 100', 'Failed requests', 'Processor seconds per 1,000', 'Memory'].forEach((title) => html('th', '', head, title));
    const body = html('tbody', '', table);
    everyLevel.forEach((index) => BACKENDS.forEach((backend) => {
      const result = run(endpoint, backend.key, index);
      const row = html('tr', '', body);
      [labels[index], backend.name, int(result.rps), ms(wait(result, 50)), ms(wait(result, 99)), int(failed(result)),
        one.format((result.cpu_seconds[backend.key] / result.requests) * 1000), `${int(result.memory_bytes / 2 ** 20)} MB`,
      ].forEach((value) => html('td', '', row, value));
    }));

    const cost = [{ label: '', php: (topPhp.cpu_seconds.php / topPhp.requests) * 1000, rust: (topRust.cpu_seconds.rust / topRust.requests) * 1000 }];
    barChart($('chart-cpu'), cost, (value) => `${one.format(value)} s`, 'Processor seconds for 1,000 requests');
    const memory = [{ label: '', php: topPhp.memory_bytes / 2 ** 20, rust: topRust.memory_bytes / 2 ** 20 }];
    barChart($('chart-memory'), memory, (value) => `${int(value)} MB`, 'Memory in use under load');
    renderCrowd();
  }

  function renderOverview() {
    const keys = Object.keys(data.endpoints);
    const rows = keys.map((endpoint) => {
      const php = best(endpoint, 'php').rps;
      const rust = best(endpoint, 'rust').rps;
      return { label: PAGES[endpoint][0], note: `${times(rust / php)} more with Rust`, php, rust, ratio: rust / php };
    });
    barChart($('chart-pages'), rows, (value) => `${int(value)} / s`, 'Best requests per second for each page');
    const ratios = rows.map((row) => row.ratio);
    const average = Math.exp(ratios.reduce((sum, ratio) => sum + Math.log(ratio), 0) / ratios.length);
    $('hero-number').textContent = times(average);
    $('hero-caption').textContent = `more requests answered per second by Rust. This is the average over the ${rows.length} pages we tested, each backend at its best. The smallest gain was ${times(Math.min(...ratios))} and the largest was ${times(Math.max(...ratios))}.`;
  }

  // Experiment 1

  const ROUNDS = 20;
  const lanes = Object.fromEntries([...document.querySelectorAll('.lane')].map((lane) => [lane.dataset.backend, lane]));

  function resetRace() {
    for (const lane of Object.values(lanes)) {
      const bars = lane.querySelector('.lane-bars');
      bars.replaceChildren();
      for (let index = 0; index < ROUNDS; index += 1) html('i', '', bars);
      lane.querySelector('.lane-result').textContent = 'Waiting...';
    }
    $('race-verdict').textContent = '';
  }

  const median = (values) => [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];

  async function race() {
    const button = $('race-start');
    const endpoint = $('race-endpoint').value;
    const results = { php: [], rust: [] };
    button.disabled = true;
    resetRace();

    const draw = () => {
      const tallest = Math.max(1, ...Object.values(results).flat().map((result) => result.backend));
      for (const [backend, lane] of Object.entries(lanes)) {
        const bars = lane.querySelectorAll('.lane-bars i');
        results[backend].forEach((result, index) => {
          bars[index].className = 'done';
          bars[index].style.height = `${Math.max(3, (result.backend / tallest) * 100)}%`;
        });
        if (results[backend].length) {
          const done = results[backend];
          lane.querySelector('.lane-result').textContent =
            `${done.length} of ${ROUNDS} answers. Backend time: ${ms(median(done.map((result) => result.backend)))} typical. Round trip: ${ms(median(done.map((result) => result.trip)))} typical.`;
        }
      }
    };

    const chain = async (backend) => {
      for (let round = 0; round < ROUNDS; round += 1) {
        const started = performance.now();
        const response = await fetch(`live/${backend}/${endpoint}`, { cache: 'no-store', headers: { Accept: 'application/json' } });
        await response.arrayBuffer();
        const trip = performance.now() - started;
        if (response.status === 429) throw new Error('limit');
        if (!response.ok) throw new Error('failed');
        const seconds = Number.parseFloat(response.headers.get('X-Backend-Seconds'));
        results[backend].push({ trip, backend: Number.isFinite(seconds) ? Math.max(0.5, seconds * 1000) : trip });
        draw();
      }
      return performance.now();
    };

    try {
      const start = performance.now();
      const [php, rust] = await Promise.all([chain('php'), chain('rust')]);
      const phpTime = median(results.php.map((result) => result.backend));
      const rustTime = median(results.rust.map((result) => result.backend));
      $('race-verdict').textContent =
        `Rust answered in ${ms(rustTime)} and PHP in ${ms(phpTime)}: ${times(phpTime / rustTime)} faster inside the backend. All 20 answers took ${one.format((rust - start) / 1000)} s with Rust and ${one.format((php - start) / 1000)} s with PHP, including your connection.`;
    } catch (error) {
      $('race-verdict').textContent = error.message === 'limit'
        ? 'The site stopped the race because of its normal request limit. Wait one minute and start again.'
        : 'The race could not finish. Check your connection and start again.';
    }
    button.disabled = false;
  }

  // Experiment 2

  const crowdLanes = [...document.querySelectorAll('.crowd-lane')].map((lane) => ({
    lane, backend: lane.dataset.backend, canvas: lane.querySelector('canvas'), moving: [], waiting: 0, arrive: 0, serve: 0,
  }));
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
  let demand = 500;
  let dotSize = 10;
  let crowdVisible = false;

  function demandFromSlider() {
    const raw = 10 * 2000 ** ($('demand').value / 1000);
    const power = 10 ** Math.floor(Math.log10(raw));
    return Math.round(raw / (power / 10)) * (power / 10);
  }

  function renderCrowd() {
    if (!data) return;
    demand = demandFromSlider();
    dotSize = Math.max(1, demand / 50);
    $('demand-output').textContent = int(demand);
    $('dot-scale').textContent = dotSize <= 1 ? '1 request' : `${int(dotSize)} requests`;
    for (const item of crowdLanes) {
      const capacity = best(state.endpoint, item.backend).rps;
      item.capacity = capacity;
      item.moving = [];
      item.waiting = 0;
      const text = item.lane.querySelector('.crowd-text');
      text.replaceChildren();
      const needed = Math.ceil(demand / capacity);
      if (capacity >= demand) {
        text.append('Answers all ', html('strong', '', null, int(demand)), ` requests every second. That is ${whole.format((demand / capacity) * 100)}% of its top speed.`);
      } else {
        text.append('Answers ', html('strong', '', null, int(capacity)), ` of ${int(demand)} requests every second. ${int(demand - capacity)} more join the line every second, so visitors wait longer and longer.`);
      }
      const servers = item.lane.querySelector('.servers');
      servers.replaceChildren();
      for (let index = 0; index < Math.min(needed, 60); index += 1) html('i', '', servers);
      html('span', '', servers, `${needed === 1 ? '1 server' : `${int(needed)} servers`} needed`);
      if (still) drawCrowd(item, 0);
    }
  }

  function drawCrowd(item, elapsed) {
    const { canvas } = item;
    const context = canvas.getContext('2d');
    const width = canvas.width;
    const height = canvas.height;
    const gate = width * 0.62;
    const styles = getComputedStyle(document.documentElement);
    const colour = styles.getPropertyValue(`--${item.backend}`);
    const perSecond = demand / dotSize;
    const served = item.capacity / dotSize;

    item.arrive += perSecond * elapsed;
    while (item.arrive >= 1) {
      item.arrive -= 1;
      item.moving.push({ x: 0, y: 12 + Math.random() * (height - 24), out: false });
    }
    item.serve = Math.min(item.serve + served * elapsed, Math.max(1, served * elapsed));
    for (const dot of item.moving) {
      dot.x += (dot.out ? 520 : 260) * elapsed;
      if (!dot.out && dot.x >= gate - 8) {
        dot.gone = true;
        item.waiting += 1;
      }
    }
    while (item.serve >= 1 && item.waiting >= 1) {
      item.serve -= 1;
      item.waiting -= 1;
      item.moving.push({ x: gate + 8, y: 12 + Math.random() * (height - 24), out: true });
    }
    item.moving = item.moving.filter((dot) => !dot.gone && dot.x < width + 8);

    const rowsOfDots = Math.floor((height - 16) / 9);
    const most = Math.floor((gate - 40) / 9) * rowsOfDots;
    item.waiting = Math.min(item.waiting, most);

    context.clearRect(0, 0, width, height);
    context.fillStyle = styles.getPropertyValue('--axis');
    context.fillRect(gate, 6, 2, height - 12);
    context.fillStyle = colour;
    context.globalAlpha = 0.45;
    for (const dot of item.moving) {
      if (dot.out) continue;
      context.beginPath();
      context.arc(dot.x, dot.y, 3.5, 0, Math.PI * 2);
      context.fill();
    }
    context.globalAlpha = 1;
    const line = Math.floor(item.waiting);
    for (let index = 0; index < line; index += 1) {
      context.beginPath();
      context.arc(gate - 12 - Math.floor(index / rowsOfDots) * 9, 12 + (index % rowsOfDots) * 9, 3.5, 0, Math.PI * 2);
      context.fill();
    }
    for (const dot of item.moving) {
      if (!dot.out) continue;
      context.beginPath();
      context.arc(dot.x, dot.y, 3.5, 0, Math.PI * 2);
      context.fill();
    }
  }

  function animateCrowd() {
    let last = performance.now();
    const frame = (now) => {
      const elapsed = Math.min(0.05, (now - last) / 1000);
      last = now;
      if (crowdVisible && data) crowdLanes.forEach((item) => drawCrowd(item, elapsed));
      requestAnimationFrame(frame);
    };
    requestAnimationFrame(frame);
  }

  async function start() {
    data = await (await fetch('results.json', { cache: 'no-cache' })).json();
    for (const result of data.runs) {
      const level = data.levels.indexOf(result.connections);
      ((runs[result.endpoint] ??= {})[result.backend] ??= [])[level] = result;
    }
    const select = $('endpoint');
    for (const endpoint of Object.keys(data.endpoints)) {
      const option = html('option', '', select, PAGES[endpoint][0]);
      option.value = endpoint;
    }
    select.value = state.endpoint;
    $('level').max = data.levels.length - 1;
    $('machine').textContent = `Test server: ${data.machine.cpu}, ${data.machine.cores} processor cores, ${data.machine.memory_gb} GB memory, Linux ${data.machine.kernel}. Measured on ${data.measured_at}.`;

    select.addEventListener('change', () => { state.endpoint = select.value; renderResults(); });
    $('level').addEventListener('input', (event) => { state.level = Number(event.target.value); renderResults(); });
    document.querySelectorAll('input[name="stat"]').forEach((input) => input.addEventListener('change', () => { state.stat = Number(input.value); renderResults(); }));
    $('demand').addEventListener('input', renderCrowd);
    $('race-start').addEventListener('click', race);
    resetRace();
    Object.values(lanes).forEach((lane) => { lane.querySelector('.lane-result').textContent = 'Not started'; });

    renderOverview();
    renderResults();
    let resizing;
    addEventListener('resize', () => {
      clearTimeout(resizing);
      resizing = setTimeout(() => { renderOverview(); renderResults(); }, 150);
    });
    addEventListener('scroll', hideTip, { passive: true });
    new IntersectionObserver((entries) => { crowdVisible = entries[0].isIntersecting; }).observe(document.querySelector('.crowd'));
    if (!still) animateCrowd();
  }

  start().catch(() => { $('hero-caption').textContent = 'The measurements could not be loaded. Reload the page.'; });
})();
