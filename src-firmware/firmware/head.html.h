R"PAGE(<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>DragonBridge</title>
<meta name="htmx-config" content='{"history":false,"includeIndicatorCSS":false}'>
<script src="/htmx-4.0.2.js"></script>
<style>
/* The look of the DragonBridge app: colours from src/app/global.css. */
:root { color-scheme: light dark; --background: oklch(0.945 0.008 255); --foreground: oklch(0.24 0.035 262); --card: oklch(0.99 0.002 255); --primary: oklch(0.38 0.085 260); --primary-foreground: oklch(0.99 0 0); --secondary: oklch(0.9 0.035 258); --muted: oklch(0.925 0.01 255); --muted-foreground: oklch(0.46 0.03 260); --destructive: oklch(0.55 0.2 27); --success: oklch(0.5 0.13 155); --warning: oklch(0.55 0.12 70); --border: oklch(0.86 0.012 255); --input: oklch(0.8 0.014 255); --ring: oklch(0.5 0.1 260); --stage: oklch(0.905 0.012 255); --stage-light: oklch(0.955 0.006 255); --track: oklch(0.87 0.012 255); --live: oklch(0.8 0.155 82); --lamp-red: oklch(0.63 0.22 27); }
@media (prefers-color-scheme: dark) { :root { --background: oklch(0.235 0.022 262); --foreground: oklch(0.95 0.006 255); --card: oklch(0.285 0.024 262); --primary: oklch(0.7 0.115 257); --primary-foreground: oklch(0.17 0.03 262); --secondary: oklch(0.38 0.05 260); --muted: oklch(0.33 0.025 262); --muted-foreground: oklch(0.76 0.02 258); --destructive: oklch(0.7 0.18 27); --success: oklch(0.78 0.15 155); --warning: oklch(0.8 0.13 82); --border: oklch(0.38 0.025 262); --input: oklch(0.44 0.026 262); --ring: oklch(0.7 0.115 257); --stage: oklch(0.44 0.03 260); --stage-light: oklch(0.6 0.03 260); --track: oklch(0.4 0.024 262); } }
* { box-sizing: border-box; margin: 0; }
body { background: var(--background); color: var(--foreground); font: 15px/1.5 'Segoe UI Variable Text', 'Segoe UI', system-ui, sans-serif; }
#page { display: grid; grid-template-columns: 12.25rem minmax(0, 1fr); min-height: 100vh; }
h2 { font-size: 26px; line-height: 1.25; font-weight: 600; margin-bottom: 14px; }
h3 { font-size: 16px; font-weight: 600; }
.hint { color: var(--muted-foreground); font-size: 14px; }
.ok { color: var(--success); } .warn { color: var(--warning); } .bad { color: var(--destructive); }
[hidden] { display: none !important; }

/* Navigation. The pages are radio buttons, so they need no script. */
nav { position: sticky; top: 0; height: 100vh; display: flex; flex-direction: column; gap: 2px; padding: 20px 12px; background: var(--card); border-right: 1px solid var(--border); }
h1 { padding: 0 12px 20px; font-size: 17px; }
nav svg { width: 18px; height: 18px; flex: none; }
svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
.tab { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 6px; font-weight: 500; color: var(--muted-foreground); cursor: pointer; }
.tab:hover { background: var(--muted); }
.tab:has(:checked) { background: var(--primary); color: var(--primary-foreground); }
.tabs { display: grid; gap: 2px; }
.tab input, .off { position: absolute; opacity: 0; pointer-events: none; }
.state { margin-top: auto; padding: 0 12px; display: grid; gap: 6px; font-size: 14px; color: var(--muted-foreground); }
.pane { display: none; }
#page:has(#tab0:checked) .pane0, #page:has(#tab1:checked) .pane1, #page:has(#tab2:checked) .pane2, #page:has(#tab3:checked) .pane3, #page:has(#tab4:checked) .pane4 { display: block; }
main { min-width: 0; }
.list { max-width: 48rem; padding: 30px 40px 90px; }

/* One setting to a row, or stacked with a control below. */
.item { display: flex; align-items: center; gap: 14px; padding: 14px 0; border-bottom: 1px solid var(--border); }
.item > :first-child { flex: 1; min-width: 0; }
.setting { display: block; padding: 20px 0; border-top: 1px solid var(--border); }
.setting > .head { display: flex; justify-content: space-between; gap: 14px; }
.setting > :not(.head, .hint) { margin-top: 12px; }
.row { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.num { font-variant-numeric: tabular-nums; }

button { min-height: 36px; padding: 6px 16px; font: inherit; font-size: 14px; font-weight: 500; color: inherit; background: var(--background); border: 1px solid var(--border); border-radius: 6px; cursor: pointer; }
button:hover { background: var(--secondary); }
button.main { background: var(--primary); border-color: var(--primary); color: var(--primary-foreground); }
button.main:hover { opacity: .9; }
button.set::after { content: "\2713"; margin-left: 8px; font-weight: 700; color: var(--success); }
select, input[type=text], input[type=password] { width: 100%; height: 36px; padding: 0 12px; font: inherit; font-size: 14px; color: inherit; background: var(--card); border: 1px solid var(--input); border-radius: 6px; }
.item select { width: 15rem; flex: none; }
input[type=range] { appearance: none; width: 100%; height: 6px; border-radius: 3px; background: linear-gradient(var(--primary), var(--primary)) 0 / var(--at, 50%) no-repeat var(--track); }
input[type=range]::-webkit-slider-thumb { appearance: none; width: 18px; height: 18px; border-radius: 50%; background: var(--card); border: 1.5px solid var(--primary); cursor: pointer; }
input[type=range]::-moz-range-thumb { width: 16px; height: 16px; border-radius: 50%; background: var(--card); border: 1.5px solid var(--primary); cursor: pointer; }
.item input[type=range] { width: 15rem; flex: none; }
input.switch { appearance: none; flex: none; width: 34px; height: 20px; border-radius: 10px; background: var(--input); cursor: pointer; }
input.switch::before { content: ""; display: block; width: 16px; height: 16px; margin: 2px; border-radius: 50%; background: var(--card); transition: translate .15s; }
input.switch:checked { background: var(--primary); }
input.switch:checked::before { translate: 14px; }
:is(button, select, input, summary):focus-visible, label:has(:focus-visible):is(.tab, .view) { outline: 3px solid color-mix(in oklab, var(--ring) 50%, transparent); outline-offset: 1px; }

#page:has(#view0:focus-visible) [for=view0], #page:has(#view1:focus-visible) [for=view1], #page:has(#view2:focus-visible) [for=view2], #page:has(#view3:focus-visible) [for=view3], #page:has(#view4:focus-visible) [for=view4], #page:has(#view5:focus-visible) [for=view5], #page:has(#view6:focus-visible) [for=view6], #page:has(#view7:focus-visible) [for=view7] { outline: 3px solid color-mix(in oklab, var(--ring) 50%, transparent); outline-offset: 1px; }

/* A lever: what it does now on the left, its settings on the right. */
.lever { display: none; grid-template-columns: minmax(0, 1fr) 27.5rem; height: 100vh; }
#page:has(#view0:checked) .lever0, #page:has(#view1:checked) .lever1, #page:has(#view2:checked) .lever2, #page:has(#view3:checked) .lever3, #page:has(#view4:checked) .lever4, #page:has(#view5:checked) .lever5, #page:has(#view6:checked) .lever6, #page:has(#view7:checked) .lever7 { display: grid; }
.stage { position: relative; display: grid; place-items: center; background: radial-gradient(ellipse at 50% 42%, var(--stage-light), var(--stage) 70%); overflow: hidden; }
.views { position: absolute; z-index: 1; top: 24px; left: 28px; right: 28px; display: flex; flex-wrap: wrap; gap: 6px; }
.view { padding: 8px 14px; border-radius: 6px; font-weight: 600; background: color-mix(in oklab, var(--card) 55%, transparent); cursor: pointer; }
.view:hover { background: var(--card); }
#page:has(#view0:checked) [for=view0], #page:has(#view1:checked) [for=view1], #page:has(#view2:checked) [for=view2], #page:has(#view3:checked) [for=view3], #page:has(#view4:checked) [for=view4], #page:has(#view5:checked) [for=view5], #page:has(#view6:checked) [for=view6], #page:has(#view7:checked) [for=view7] { background: var(--card); box-shadow: 0 0 0 1.5px var(--primary); }
.desk { width: min(78%, 30rem); height: auto; stroke: none; }
.desk .body { fill: oklch(0.5 0.075 258); } .desk .side { fill: oklch(0.36 0.02 262); } .desk .slot { fill: oklch(0.27 0.012 262); }
.desk .arm { fill: oklch(0.22 0.01 262); } .desk .mark { fill: var(--live); } .desk .stop { fill: var(--lamp-red); } .desk .tick { fill: oklch(0.92 0.01 255); }
.angle { display: contents; }
.moving { transform-box: view-box; transform-origin: 200px 236px; rotate: var(--angle, 0deg); transition: rotate .2s linear; }
.away .moving { opacity: .45; }
.value { position: absolute; left: 32px; bottom: 28px; }
.value b { display: block; font-size: 44px; line-height: 1.25; font-weight: 600; letter-spacing: -.02em; font-variant-numeric: tabular-nums; }
aside { min-height: 0; overflow: auto; background: var(--card); border-left: 1px solid var(--border); padding: 26px 26px 80px; }
aside h2 + .setting { border-top: 0; padding-top: 0; }
.track { position: relative; height: 34px; border-radius: 6px; background: var(--track); overflow: hidden; }
.track i { position: absolute; top: 0; bottom: 0; }
.track .zone { background: var(--input); } .track .stop { left: 0; background: var(--destructive); } .track .live { background: var(--live); }
.track .now { width: 4px; margin-left: -2px; background: var(--foreground); }
.ends { display: flex; justify-content: space-between; font-size: 13px; color: var(--muted-foreground); }
.track + .ends { margin-top: 6px !important; }
.points { display: flex; flex-wrap: wrap; gap: 8px; } .points button { flex: 1; padding: 6px 8px; }

#buttons { display: grid; grid-template-columns: repeat(auto-fill, minmax(48px, 1fr)); gap: 6px; margin: 14px 0; }
#buttons span { display: grid; place-items: center; height: 40px; border: 1px solid var(--border); border-radius: 6px; background: var(--card); color: var(--muted-foreground); font-variant-numeric: tabular-nums; }
#buttons span.on { background: var(--live); border-color: var(--live); color: oklch(0.22 0.03 80); font-weight: 700; }

/* Diagnosis: one check to a row. */
.checks { display: flex; flex-wrap: wrap; gap: 6px 18px; margin-bottom: 10px; }
.checks span { display: inline-flex; align-items: center; gap: 6px; }
.checks svg, .check-row svg { flex: none; width: 20px; height: 20px; }
.try { color: var(--muted-foreground); }
.part { margin: 28px 0 6px; }
.check-row { display: flex; align-items: flex-start; gap: 12px; padding: 10px 0; border-bottom: 1px solid var(--border); }
.check-row svg { margin-top: 2px; }
.check-row div { flex: 1; min-width: 0; color: var(--foreground); }
.check-row p { font-size: 14px; }
.check-row div button { margin-top: 8px; }
.check-row .num { display: inline-block; }
.check-row button { color: var(--foreground); }
.check-row button[aria-pressed=true] { background: var(--live); border-color: var(--live); color: oklch(0.22 0.03 80); }

details { border: 1px solid var(--border); border-radius: 8px; background: var(--card); margin-top: 8px; }
details[open] { border-color: var(--primary); }
summary { display: flex; align-items: center; gap: 12px; min-height: 48px; padding: 0 16px; font-weight: 500; cursor: pointer; list-style: none; }
summary::-webkit-details-marker { display: none; }
summary .name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
summary svg { width: 16px; height: 16px; color: var(--muted-foreground); }
details form { display: grid; gap: 12px; padding: 4px 16px 16px; }
.check { display: flex; align-items: center; gap: 8px; font-size: 14px; }
.signal { display: inline-flex; align-items: flex-end; gap: 2px; height: 14px; }
.signal i { width: 4px; background: var(--input); border-radius: 1px; }
.signal i:nth-child(1) { height: 5px; } .signal i:nth-child(2) { height: 8px; } .signal i:nth-child(3) { height: 11px; } .signal i:nth-child(4) { height: 14px; }
.signal i.on { background: var(--foreground); }
.spin { width: 14px; height: 14px; border: 2px solid var(--input); border-top-color: var(--primary); border-radius: 50%; animation: spin 1s linear infinite; }
@keyframes spin { to { transform: rotate(1turn); } }
#wifi > p, #wifistate { margin: 12px 0; }
#wifistate > * + * { margin-top: 10px; }

/* Appears when something is not saved, like in the app. */
.savebar { position: fixed; z-index: 2; left: 12.25rem; right: 0; bottom: 0; display: none; align-items: center; gap: 10px; padding: 12px 24px; background: var(--card); border-top: 1px solid var(--border); }
.dirty .savebar { display: flex; }
.savebar span { margin-right: auto; }
#message { position: fixed; z-index: 3; top: 20px; left: 50%; translate: -50%; max-width: calc(100vw - 40px); padding: 12px 18px; border: 1px solid var(--border); border-radius: 8px; background: var(--card); box-shadow: 0 4px 16px oklch(0 0 0 / .14); font-size: 14px; font-weight: 500; }
#message:empty { display: none; }
#message:not(.stay) { animation: gone .3s 5s forwards; }
@keyframes gone { to { opacity: 0; visibility: hidden; } }
@media (prefers-reduced-motion: reduce) { .moving { transition: none; } .spin { animation-duration: 4s; } }

@media (max-width: 62rem) { .lever { grid-template-columns: 1fr; height: auto; } .stage { height: 25rem; } .desk { width: min(70%, 18rem); align-self: start; margin-top: 48px; } aside { border-left: 0; } }
@media (max-width: 44rem) {
  #page { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto 1fr; }
  nav { z-index: 2; height: auto; flex-flow: row wrap; padding: 10px 12px; border-right: 0; border-bottom: 1px solid var(--border); }
  h1 { padding: 0 4px; }
  .state { margin: 0 0 0 auto; padding: 2px 4px; font-size: 13px; }
  .state .board { display: none; }
  .tabs { order: 1; flex: 1 0 100%; display: flex; gap: 2px; margin-top: 6px; }
  .tab { flex: 1; flex-direction: column; gap: 2px; padding: 6px 2px; font-size: 12px; }
  .list { padding: 20px 16px; } aside { padding: 20px 16px 80px; } .views { top: 14px; left: 14px; right: 14px; } .value { left: 18px; bottom: 14px; }
  .item { flex-wrap: wrap; } .item > :first-child { flex-basis: 12rem; } .item select, .item input[type=range] { width: 100%; flex: 1 1 12rem; }
  .savebar { left: 0; padding: 12px 16px; flex-wrap: wrap; }
}
</style>
<script>
function slide(e) {
  e.style.setProperty('--at', (e.value - e.min) / (e.max - e.min) * 100 + '%')
  const o = e.parentElement.querySelector('output')
  if (o) o.value = Number(e.value).toFixed(1)
}
</script>
</head>
<body hx-headers:inherited='{"X-DragonBridge":"1"}' hx-include:inherited="[name=language], [name=tab], [name=view]">
<i hx-get="/live" hx-trigger="every 200ms" hx-include="[name=revision], [name=language]" hx-swap="none" hx-config="timeout:3000"
  hx-on::error="const link = document.getElementById('link'); link.textContent = link.dataset.lost; link.className = 'bad'"></i>
)PAGE"
