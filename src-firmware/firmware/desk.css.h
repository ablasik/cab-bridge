R"CSS(
/* Shared instrument colours. The configurator also works without internet access. */
:root {
  color-scheme: dark;
  --paper:#0b1421; --surface:#142436; --field:#102030; --line:#2b4056; --focus:#12435b;
  --ink:#f1f6fc; --muted:#b1c6d9; --dim:#90a9c0; --cyan:#5de4e5; --green:#72e5aa;
  --amber:#ffc56b; --red:#ff8b82; --bar:calc(68px + env(safe-area-inset-bottom));
  font: 400 16px/1.45 Roboto, system-ui, sans-serif;
  background:var(--paper); color:var(--ink);
  scroll-padding-bottom:calc(var(--bar) + 116px);
}
* { box-sizing:border-box; margin:0; }
[hidden],.panel-hidden,.pane,.lever,.savebar,#message:empty { display:none !important; }
body { overflow-wrap:anywhere; -webkit-text-size-adjust:100%; }
#page { max-width:1100px; margin:auto; }
main { min-width:0; padding:16px 16px calc(var(--bar) + 24px); }
#page:has(.dirty) main { padding-bottom:calc(var(--bar) + 132px); }
.list { max-width:720px; margin:auto; }
h1,h2,h3,b,strong { font-weight:700; }
h1,h2,h3 { line-height:1.2; text-wrap:balance; }
h1 { font-size:clamp(21px,5.9vw,28px); letter-spacing:-.025em; }
h2 { font-size:26px; letter-spacing:-.015em; margin:6px 0 12px; }
h3 { font-size:17px; }
.hint,.board,.ends { color:var(--muted); font-size:14px; }
.num,.value,.level,#buttons { font-variant-numeric:tabular-nums; }
.ok { color:var(--green); } .warn { color:var(--amber); } .bad { color:var(--red); }
.try { color:var(--muted); }
svg { width:22px; height:22px; flex:none; fill:none; stroke:currentColor; stroke-width:1.8; stroke-linecap:round; stroke-linejoin:round; }
.row { display:flex; flex-wrap:wrap; gap:8px; align-items:center; }

/* Leave the bottom edge for one-handed navigation, even when the save bar is open. */
header {
  background:linear-gradient(90deg,#0b1726 14%,#0b1726e8 35%,transparent 59%),var(--night) right center/clamp(455px,130vw,760px) auto no-repeat,#0b1726;
  padding:13px 18px; min-height:74px; border-bottom:1px solid var(--line);
}
#link { display:inline-grid; justify-items:start; margin-top:4px; font-size:13px; }
#link > span { grid-area:1/1; display:inline-flex; align-items:center; gap:7px; }
#link > span::before { content:""; width:7px; height:7px; border-radius:50%; background:currentColor; flex:none; }
#link .bad { background:var(--paper); }
/* Every answer of the desk brings these elements anew. After 3 s without one the page says so. */
#link > :first-child { animation:gone 0s 3s forwards; }
.lost { visibility:hidden; animation:lost 0s 3s forwards; }
@keyframes lost { to { visibility:visible; } }
.stale { position:absolute; z-index:3; inset:0; background:var(--paper); opacity:.5; pointer-events:none; }
.tabs {
  position:fixed; z-index:4; inset:auto 0 0; display:flex; align-items:stretch;
  height:var(--bar); padding:0 max(4px, env(safe-area-inset-right)) env(safe-area-inset-bottom) max(4px, env(safe-area-inset-left));
  background:var(--surface); border-top:1px solid var(--line);
}
.tab { position:relative; flex:1 1 0; min-width:0; display:flex; flex-direction:column; align-items:center; justify-content:center;
  gap:5px; font-size:clamp(11px,3vw,14px); color:var(--muted); cursor:pointer; }
.tab:has(:checked) { color:var(--cyan); }
.tab:has(:checked)::before { content:""; position:absolute; inset:0 20% auto; height:3px; border-radius:0 0 4px 4px; background:currentColor; }
.tab input,.off { position:absolute; opacity:0; width:1px; height:1px; pointer-events:none; }
#page:has(#tab0:checked) .pane0,#page:has(#tab1:checked) .pane1,#page:has(#tab2:checked) .pane2,
#page:has(#tab3:checked) .pane3,#page:has(#tab4:checked) .pane4 { display:block !important; }
#page:has(#view0:checked) .lever0,#page:has(#view1:checked) .lever1,#page:has(#view2:checked) .lever2,#page:has(#view3:checked) .lever3,
#page:has(#view4:checked) .lever4,#page:has(#view5:checked) .lever5,#page:has(#view6:checked) .lever6,#page:has(#view7:checked) .lever7 { display:grid !important; }

/* Controls */
button,select,input,summary,.view,.tab { touch-action:manipulation; }
button,select,input { font:inherit; color:inherit; min-width:0; }
button,select,input[type=text],input[type=password] {
  border-radius:10px; border:1px solid #405872; background:var(--surface);
  min-height:46px; padding:10px 13px; max-width:100%;
}
button { cursor:pointer; font-size:15px; }
button.main,button[aria-pressed=true] { background:var(--cyan); color:#06202a; border-color:var(--cyan); font-weight:700; }
button:active,.view:active,summary:active { background:var(--focus); color:var(--ink); }
button:disabled { opacity:.55; cursor:default; }
select,input[type=text],input[type=password] { width:100%; font-size:16px; }
select { padding-right:6px; text-overflow:ellipsis; }
input[type=range] { appearance:none; width:100%; min-height:44px; margin:0; background:none; overflow:hidden; }
/* The image of the border is the line: cyan before the thumb, grey after it, as far as the slider goes. */
input[type=range]::-webkit-slider-thumb { appearance:none; width:24px; height:24px; border-radius:50%; background:radial-gradient(var(--cyan) 8.5px,var(--paper) 9.5px);
  border-image:linear-gradient(90deg,var(--cyan) 50%,#395168 0) 0 1/9px 100vw/0 100vw; }
input[type=range]::-moz-range-track { height:6px; background:#395168; }
input[type=range]::-moz-range-progress { height:6px; background:var(--cyan); }
input[type=range]::-moz-range-thumb { width:20px; height:20px; border-radius:50%; border:3px solid var(--paper); background:var(--cyan); }
.level { display:flex; align-items:center; gap:4px; width:100%; color:var(--cyan); }
.level output { min-width:3ch; text-align:right; }
.level input { margin-right:12px; }
input.switch { appearance:none; flex:none; width:48px; height:28px; border-radius:20px; background:#425669; cursor:pointer; }
input.switch::before { content:""; display:block; width:22px; height:22px; margin:3px; border-radius:50%; background:var(--ink); }
input.switch:checked { background:var(--cyan); }
input.switch:checked::before { transform:translateX(20px); background:var(--paper); }
:is(button,select,input,summary):focus-visible,.tab:has(:focus-visible),
#page:has(#view0:focus-visible) [for=view0],#page:has(#view1:focus-visible) [for=view1],#page:has(#view2:focus-visible) [for=view2],#page:has(#view3:focus-visible) [for=view3],
#page:has(#view4:focus-visible) [for=view4],#page:has(#view5:focus-visible) [for=view5],#page:has(#view6:focus-visible) [for=view6],#page:has(#view7:focus-visible) [for=view7] { outline:2px solid var(--cyan); outline-offset:2px; }

/* Live lever and stored positions */
.lever { grid-template-columns:minmax(0,1fr); gap:18px; }
.views { display:flex; gap:5px; flex-wrap:wrap; }
.view { padding:11px 8px; flex:1 0 auto; min-height:44px; text-align:center; font-size:15px; cursor:pointer; color:var(--muted); border-radius:9px; background:var(--surface); }
#page:has(#view0:checked) [for=view0],#page:has(#view1:checked) [for=view1],#page:has(#view2:checked) [for=view2],#page:has(#view3:checked) [for=view3],
#page:has(#view4:checked) [for=view4],#page:has(#view5:checked) [for=view5],#page:has(#view6:checked) [for=view6],#page:has(#view7:checked) [for=view7] { background:var(--focus); color:var(--cyan); box-shadow:inset 0 0 0 1px var(--cyan); }
.stage { position:relative; display:grid; grid-template-columns:45% minmax(0,1fr); gap:10px 16px; align-items:center; }
.angle { position:relative; width:100%; max-width:240px; justify-self:center; aspect-ratio:160/152; background:var(--scale) center/contain no-repeat; }
.angle::before,.angle::after { content:""; position:absolute; inset:0; background:var(--handle) center/contain no-repeat; transform-origin:50% 71.05%; transform:rotate(var(--angle,0deg)); transition:transform .19s linear; }
.angle::after { background-image:var(--base); transform:none; }
.away::before { opacity:.45; }
.value b { display:block; color:var(--ink); font-size:clamp(34px,10vw,50px); letter-spacing:-.03em; line-height:1.15; }
.value { color:var(--cyan); font-size:18px; }
.value .hint { margin-top:4px; }
.offset { color:var(--ink); margin-top:5px; font-size:14px; }
.value { min-height:136px; display:flex; flex-direction:column; justify-content:center; }
.range { grid-column:1/-1; }
.track { position:relative; height:12px; border-radius:4px; background:#304760; overflow:hidden; }
.track i { position:absolute; top:0; bottom:0; }
.track .zone { background:#688196; } .track .stop { background:var(--red); } .track .live { background:var(--cyan); }
.zero { display:flex; justify-content:space-between; color:var(--muted); font-size:14px; padding:4px 2px; }
.zero b { color:var(--cyan); }
.track .zero-mark { z-index:1; width:2px !important; background:var(--cyan); margin-left:-1px; }
.track .now { z-index:2; width:4px; margin-left:-2px; background:#fff; }
.ends { display:flex; justify-content:space-between; margin-top:5px; gap:8px; font-size:13px; }
.ends span:last-child { text-align:right; }
aside { min-width:0; }
.calibration { position:relative; border-top:1px solid var(--line); padding-top:16px; }
.calibration h2 { font-size:22px; margin:0 60px 6px 0; }
.progress { position:absolute; top:18px; right:0; color:var(--cyan); white-space:nowrap; }
.points { display:grid; gap:8px; margin:14px 0 20px; }
.points button { display:flex; gap:10px; align-items:center; text-align:left; min-height:52px; padding:9px 12px; font-size:16px; }
.points button .num { flex:none; width:28px; line-height:28px; border-radius:50%; background:var(--focus); color:var(--cyan); text-align:center; }
.points span:last-child { color:var(--cyan); font-size:14px; margin-left:auto; }
.points button.set { border-color:var(--line); }
.lever:not(:has(.points [data-neutral].set)) .neutral-only { display:none; }
.points button:not(.set):first-of-type,.points .set + button:not(.set) { border-color:var(--cyan); background:var(--focus); }
.points button:not(.set) ~ button:not(.set) { border-color:#405872; background:var(--surface); }
.points button.set span:last-child { color:var(--green); }
.points button.set span:last-child::before { content:"✓ "; }
.points button.set .num { color:var(--muted); background:#263c52; }
.setting,.item { display:block; padding:18px 0; border-top:1px solid var(--line); }
.setting .head,.item:has(.switch) { display:flex; align-items:center; justify-content:space-between; gap:14px; }
.setting .head b { white-space:nowrap; color:var(--cyan); }
.setting > :not(.hint,.head,h3):not(:first-child),.item > select { margin-top:10px; }
.setting .hint,.item .hint { margin-top:5px; }
.board { margin:12px 0 18px; }
.board::before { content:""; display:inline-block; width:8px; height:8px; border-radius:50%; margin-right:8px; background:var(--cyan); }
aside > .setting { margin-top:14px; }
aside .bad { background:transparent; border-color:#85494a; }
details { border:1px solid var(--line); border-radius:12px; background:var(--surface); margin-top:10px; }
summary { display:flex; align-items:center; gap:12px; min-height:54px; padding:10px 14px; font-weight:500; cursor:pointer; list-style:none; }
summary::-webkit-details-marker { display:none; }
summary::after { content:""; width:8px; height:8px; border:solid var(--cyan); border-width:0 2px 2px 0; transform:rotate(45deg); margin:-4px 3px 0 auto; flex:none; }
details[open] { border-color:#417488; }
details[open] > summary::after { transform:rotate(225deg); margin-top:4px; }
.adjust { padding:0 14px; }
.adjust summary { padding-inline:0; }
.adjust summary svg,.calibration h2 svg { color:var(--cyan); }
.calibration h2 { display:flex; align-items:center; gap:9px; }
.adjust[open] { padding-bottom:14px; }
.adjust > .setting:last-child { padding-bottom:0; }
.adjust > button { margin-top:14px; }
.adjust select,details input[type=text],details input[type=password] { background:var(--paper); }

/* Input matrix, self-test and wireless setup */
#modules { margin-top:10px; font-size:14px; }
#buttons { display:grid; grid-template-columns:repeat(8,minmax(0,1fr)); gap:4px; margin:18px 0 22px; }
#buttons span { display:grid; place-items:center; height:clamp(30px,8.5vw,46px); border-radius:6px; background:var(--surface); color:var(--muted); font-size:15px; }
#buttons .on { background:var(--cyan); color:var(--paper); font-weight:700; }
.pane1 .row button { flex:auto; }
.checks { display:grid; grid-template-columns:1fr 1fr; gap:8px; margin:14px 0; }
.checks span { display:flex; align-items:center; gap:8px; padding:10px; background:var(--surface); border-radius:9px; font-size:14px; }
.checks span { min-width:0; }
.checks b { margin-left:auto; }
.part { margin:28px 0 10px; }
.check-row { display:flex; align-items:flex-start; gap:10px; padding:14px 0; border-top:1px solid var(--line); }
.check-row svg { margin-top:1px; }
.check-row div { flex:1; min-width:0; color:var(--ink); }
.check-row p { font-size:14px; margin-top:4px; }
.check-row div button { margin-top:10px; }
.check-row button { color:var(--ink); }
.check-row button[aria-pressed=true] { color:var(--paper); }
.check-row .num { display:inline-block; }
summary .name { flex:1; min-width:0; }
summary svg { width:18px; height:18px; color:var(--muted); }
details form { display:grid; gap:14px; padding:4px 14px 14px; }
details form label { min-width:0; }
details input { margin-top:6px; }
.check { display:flex; align-items:center; gap:10px; min-height:44px; }
.check input { width:20px; height:20px; accent-color:var(--cyan); margin:0; }
.signal { display:inline-flex; align-items:flex-end; gap:2px; height:18px; }
.signal i { width:4px; background:#46617b; border-radius:1px; }
.signal i:nth-child(1) { height:6px; } .signal i:nth-child(2) { height:10px; } .signal i:nth-child(3) { height:14px; } .signal i:nth-child(4) { height:18px; }
.signal i.on { background:var(--cyan); }
.spin { width:16px; height:16px; border:2px solid var(--line); border-top-color:var(--cyan); border-radius:50%; animation:spin 1s linear infinite; }
@keyframes spin { to { transform:rotate(1turn); } }
#wifi > p,#wifistate { margin:14px 0; }
#wifistate > * + * { margin-top:10px; }
#wifi h3 { margin-top:24px; }

/* A save is a restart. Keep the decision visible on every page. */
.savebar { position:fixed; z-index:3; inset:auto 0 var(--bar); padding:10px 14px; align-items:center; gap:6px 10px;
  background:var(--field); border-top:1px solid #416079; box-shadow:0 -10px 22px #0004; }
.dirty + .savebar { display:grid !important; grid-template-columns:auto 1fr; }
.savebar span { grid-column:1/-1; color:var(--amber); font-size:14px; }
.savebar button { padding-inline:8px; }
#message { position:fixed; z-index:5; top:calc(10px + env(safe-area-inset-top)); left:50%; transform:translateX(-50%);
  width:max-content; max-width:calc(100% - 24px); padding:12px 18px; border:1px solid currentColor; border-radius:10px;
  background:var(--surface); box-shadow:0 6px 24px #0006; font-size:15px; pointer-events:none; }
#message:not(.stay) { animation:gone .2s 5s forwards; }
@keyframes gone { to { opacity:0; visibility:hidden; } }
@media (prefers-reduced-motion:reduce) { .angle::before { transition:none; } .spin { animation:none; } }
@media (max-width:359px) {
  main { padding-inline:12px; }
  header { padding-inline:13px; background-size:auto,126% auto,auto; }
  .tab { flex:auto; }
  .savebar button { font-size:14px; }
  .view { font-size:14px; }
  .points button { font-size:15px; gap:8px; padding-inline:9px; }
  .checks span { gap:5px; padding:7px; }
}
@media (min-width:540px) {
  main { padding:22px 26px calc(var(--bar) + 32px); }
  header { padding-left:28px; min-height:90px; }
  .stage { grid-template-columns:48% 1fr; }
  .item { display:flex; align-items:center; gap:20px; justify-content:space-between; }
  .item > select,.item .level { flex:0 0 46%; min-width:0; margin-top:0; }
  .dirty + .savebar { grid-template-columns:1fr auto auto; }
  .savebar span { grid-column:auto; }
}
@media (min-width:800px) {
  :root { --bar:0px; }
  header { min-height:98px; padding-top:22px; }
  .tabs { position:sticky; top:0; height:62px; border-bottom:1px solid var(--line); border-top:none; }
  .tab { flex-direction:row; gap:9px; font-size:16px; }
  .tab:has(:checked)::before { inset:auto 15% 0; }
  .lever { grid-template-columns:minmax(0,1fr) minmax(0,1.08fr); gap:26px 40px; }
  .views { grid-column:1/-1; }
  .view { flex:0 1 auto; padding-inline:24px; }
  .stage { position:sticky; top:82px; align-self:start; grid-template-columns:minmax(0,1fr); gap:16px; text-align:center; }
  .angle { max-width:min(35vh,300px); }
  .calibration { border:0; padding:0; }
  .progress { top:3px; }
  .savebar { max-width:1100px; margin:auto; padding:14px 26px; }
  .checks { grid-template-columns:repeat(4,1fr); }
}
)CSS"
