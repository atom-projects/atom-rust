local cookies = {}

function init()
  for line in io.lines(os.getenv("BENCH_COOKIES")) do
    cookies[#cookies + 1] = line
  end
  math.randomseed(os.time() + tonumber(tostring({}):match("0x(%x+)"), 16) % 1000000)
end

function request()
  local address = string.format("10.%d.%d.%d", math.random(100, 103), math.random(0, 255), math.random(1, 254))
  return wrk.format("GET", wrk.path, {
    ["Host"] = os.getenv("BENCH_HOST"),
    ["Accept"] = "application/json",
    ["Referer"] = "https://" .. os.getenv("BENCH_HOST") .. "/",
    ["X-Forwarded-Proto"] = "https",
    ["X-Forwarded-For"] = address,
    ["Cookie"] = cookies[math.random(#cookies)],
  })
end

function done(summary, latency)
  local points = {}
  for percent = 1, 99 do
    points[#points + 1] = string.format("%.3f", latency:percentile(percent) / 1000)
  end
  local errors = summary.errors
  io.write(string.format(
    'RESULT {"requests":%d,"seconds":%.3f,"bad_status":%d,"socket_errors":%d,"timeouts":%d,"mean_ms":%.3f,"p999_ms":%.3f,"max_ms":%.3f,"percentiles_ms":[%s]}\n',
    summary.requests, summary.duration / 1000000, errors.status,
    errors.connect + errors.read + errors.write, errors.timeout,
    latency.mean / 1000, latency:percentile(99.9) / 1000, latency.max / 1000,
    table.concat(points, ",")
  ))
end
