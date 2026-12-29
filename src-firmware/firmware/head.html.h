R"PAGE(<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="theme-color" content="#0b1421">
<title>DragonBridge</title>
<meta name="htmx-config" content='{"history":false,"includeIndicatorCSS":false}'>
<link rel="stylesheet" href="/desk.css">
<script src="/htmx-4.0.2.js"></script>
<script>
function slide(e) {
  e.style.setProperty('--at', (e.value - e.min) / (e.max - e.min) * 100 + '%')
  const o = e.parentElement.querySelector('output')
  if (o) o.value = Number(e.value).toFixed(e.step === "0.1" ? 1 : 0)
}
document.addEventListener('change', e => {
  if (e.target.matches('[name=tab],[name=view]')) window.scrollTo(0, 0)
})
</script>
</head>
<body hx-headers:inherited='{"X-DragonBridge":"1"}' hx-include:inherited="[name=language], [name=tab], [name=view]">
<i hx-get="/live" hx-trigger="every 200ms" hx-include="[name=revision], [name=language]" hx-swap="none" hx-config="timeout:3000"
  hx-on::error="const link = document.getElementById('link'); link.textContent = link.dataset.lost; link.className = 'bad'"></i>
)PAGE"
