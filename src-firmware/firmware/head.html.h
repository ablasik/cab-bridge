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
</head>
<body hx-headers:inherited='{"X-DragonBridge":"1"}' hx-include:inherited="[name=language], [name=tab], [name=view]">
<i hx-get="/live" hx-trigger="every 200ms" hx-include="[name=revision], [name=language]" hx-swap="none" hx-config="timeout:3000"></i>
<i hx-get="/live" hx-trigger="change from:body target:[type=radio]" hx-include="[name=revision], [name=language]" hx-target="#page" hx-swap="beforeend swapEmpty:true show:top showTarget:window"></i>
)PAGE"
