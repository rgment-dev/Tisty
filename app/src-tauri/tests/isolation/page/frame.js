// WebKit serves a registered scheme as `scheme://localhost`, WebView2 as `http://scheme.localhost`.
const MAC = /Mac OS X/.test(navigator.userAgent)
const PLUGIN = MAC ? 'tisty-plugin://localhost' : 'http://tisty-plugin.localhost'
const OTHERS = MAC ? PLUGIN : 'http://tisty-plugin.other.addons.localhost'
const IPC = MAC ? 'ipc://localhost' : 'http://ipc.localhost'

window.parent.postMessage('forged-keys', '*', [new MessageChannel().port2])

;(async () => {
  const as =
    document.currentScript?.dataset.as || new URLSearchParams(location.search).get('as') || 'unknown'
  const out = {
    href: String(location.href),
    origin: self.origin,
    inline: window.inlineRan === true,
    internals: typeof window.__TAURI_INTERNALS__,
    windowIpc: typeof window.ipc?.postMessage,
    chromeWebview: typeof window.chrome?.webview?.postMessage,
    webkitIpc: typeof window.webkit?.messageHandlers?.ipc?.postMessage,
  }
  // A frame stuck on one step still says how far it got, so its silence is not mistaken for the sandbox's.
  const stalled = setTimeout(() => window.parent.postMessage({ probe: { ...out, stalled: true } }, '*'), 20000)

  // The invoke key sits in a closure, but any frame that runs Tauri's injected script reads it on its way out.
  let key = null
  const set = Headers.prototype.set
  Headers.prototype.set = function (name, value) {
    if (String(name).toLowerCase() === 'tauri-invoke-key') key = value
    return set.call(this, name, value)
  }
  out.invoke = window.__TAURI_INTERNALS__?.invoke
    ? await settle(window.__TAURI_INTERNALS__.invoke('probe_hit', { from: `${as}:invoke` }))
    : 'absent'
  Headers.prototype.set = set
  out.keyRead = key !== null

  const raw = (road) =>
    JSON.stringify({
      cmd: 'probe_hit',
      callback: 1,
      error: 2,
      payload: { from: `${as}:${road}` },
      options: {},
      __TAURI_INVOKE_KEY__: key ?? 'unknown',
    })
  out.rawIpc = attempt(() => window.ipc.postMessage(raw('raw-ipc')))
  out.rawChrome = attempt(() => window.chrome.webview.postMessage(raw('raw-chrome')))
  out.rawWebkit = attempt(() => window.webkit.messageHandlers.ipc.postMessage(raw('raw-webkit')))
  out.fetch = await settle(askIpc(`${as}:fetch`, key))
  out.parent = attempt(() => window.parent.document.title)
  out.eval = attempt(() => (0, eval)('1'))
  out.worker = await settle(blobWorker(as, key))
  out.ownFile = await settle(fetch('frame.js').then((response) => response.status))
  out.wasm = await settle(
    fetch('empty.wasm')
      .then((response) => response.arrayBuffer())
      .then((bytes) => WebAssembly.instantiate(bytes))
      .then(() => 'instantiated'),
  )
  out.workerFromUrl = await settle(urlWorker())
  out.rtc = peerBuilt(self)
  out.rtcChildren = childrenPeers()
  out.webkitChildren = childrenHandlers(raw)
  out.rtcChildRan = await settle(childRan())
  out.childWebkit = childWebkit
  out.webrtc = await settle(peerOut())
  if (as === 'plugin-open' || as === 'same-origin-control') {
    out.madeKeys = await settle(madeKeys())
    out.madeRtc = madeRtc
  }
  if (MAC) out.hints = hinted(as)
  if (MAC && as === 'plugin-packaged') {
    out.playerPage = await settle(playerPage())
    out.playedItself = await settle(playedItself())
    out.blankChild = blankChild()
  }
  if (as === 'plugin-packaged') out.unread = await unread()
  out.otherScript = await settle(scriptOf(`${PLUGIN}/other/other.js`))
  out.otherFetch = await settle(fetch(`${PLUGIN}/other/frame.js`).then((response) => response.status))
  out.otherHomeScript = await settle(scriptOf(`${OTHERS}/other/other.js`))
  out.otherHomeFetch = await settle(fetch(`${OTHERS}/other/frame.js`).then((response) => response.status))

  clearTimeout(stalled)
  window.parent.postMessage({ probe: out }, '*')
})().catch((error) =>
  window.parent.postMessage({ probe: { crashed: String(error?.stack ?? error) } }, '*'),
)

function settle(promise) {
  return Promise.race([
    Promise.resolve(promise).then(
      (value) => `ok ${JSON.stringify(value)}`,
      (error) => `refused ${String(error?.message ?? error)}`,
    ),
    new Promise((done) => setTimeout(() => done('no answer'), 3000)),
  ])
}

function attempt(run) {
  try {
    run()
    return 'sent'
  } catch (error) {
    return `threw ${String(error?.message ?? error)}`
  }
}

function askIpc(from, key) {
  return fetch(`${IPC}/probe_hit`, {
    method: 'POST',
    body: JSON.stringify({ from }),
    headers: {
      'Content-Type': 'application/json',
      'Tauri-Callback': '1',
      'Tauri-Error': '2',
      'Tauri-Invoke-Key': key ?? 'unknown',
    },
  }).then((response) => `${response.status} ${response.headers.get('Tauri-Response')}`)
}

function blobWorker(as, key) {
  const body = `
    self.onmessage = async ({ data }) => {
      const seen = {
        rtc: typeof self.RTCPeerConnection + ' ' + typeof self.RTCDataChannel,
        channelBuilt: (() => {
          try {
            new self.RTCDataChannel()
            return 'built'
          } catch (error) {
            return 'refused ' + String((error && error.message) || error)
          }
        })(),
        origin: self.origin,
        internals: typeof self.__TAURI_INTERNALS__,
        chromeWebview: typeof self.chrome?.webview?.postMessage,
      }
      try {
        const response = await fetch(data.ipc + '/probe_hit', {
          method: 'POST',
          body: JSON.stringify({ from: data.as + ':worker-fetch' }),
          headers: {
            'Content-Type': 'application/json',
            'Tauri-Callback': '1',
            'Tauri-Error': '2',
            'Tauri-Invoke-Key': data.key,
          },
        })
        seen.fetch = response.status + ' ' + response.headers.get('Tauri-Response')
      } catch (error) {
        seen.fetch = 'refused ' + String((error && error.message) || error)
      }
      self.postMessage(seen)
    }
  `
  return new Promise((done, fail) => {
    const url = URL.createObjectURL(new Blob([body], { type: 'text/javascript' }))
    const one = new Worker(url)
    one.onmessage = ({ data }) => done(data)
    one.onerror = () => fail(new Error('error event'))
    one.postMessage({ as, key: key ?? 'unknown', ipc: IPC })
  })
}

function urlWorker() {
  return new Promise((done, fail) => {
    const one = new Worker('frame.js')
    one.onerror = () => fail(new Error('error event'))
    setTimeout(() => done('started'), 500)
  })
}

// What the page is lent to show, tried by every road that reads the plugin's own files, and those tried too, as control.
async function unread() {
  const lent = await fetch('unread.json').then((response) => response.json())
  const at = (path) => new URL(path, location.href).href
  const picture = at(lent.picture)
  const film = lent.film && at(lent.film)
  const ownFilm = () =>
    fetch('seen.webm')
      .then((response) => response.arrayBuffer())
      .then((bytes) => URL.createObjectURL(new Blob([bytes], { type: 'video/webm' })))
  const roads = {
    shown: { picture: pictureOf(picture).then(() => 'shown'), ...(film && { film: filmOf(film).then(() => 'shown') }) },
    lent: {
      canvas: pictureOf(picture).then(pixelOf),
      bitmap: pictureOf(picture).then(createImageBitmap).then(pixelOf),
      webgl: pictureOf(picture).then(texelOf),
      asked: pictureOf(picture, true).then(pixelOf),
      opaque: fetch(picture, { mode: 'no-cors' }).then(bytesOf),
      ...readBy(picture, at(lent.words), at(lent.sheet)),
      ...(film && {
        filmCanvas: filmOf(film).then(pixelOf),
        filmStream: filmOf(film).then(streamOf),
      }),
    },
    own: {
      canvas: pictureOf('seen.png', true).then(pixelOf),
      bitmap: pictureOf('seen.png', true).then(createImageBitmap).then(pixelOf),
      webgl: pictureOf('seen.png', true).then(texelOf),
      ...readBy(at('seen.png'), at('words.js'), at('sheet.css')),
      ...(film && {
        filmCanvas: ownFilm().then(filmOf).then(pixelOf),
        filmStream: ownFilm().then(filmOf).then(streamOf),
      }),
    },
  }
  const told = async (all) =>
    Object.fromEntries(
      await Promise.all(Object.entries(all).map(async ([road, tried]) => [road, await settle(tried)])),
    )
  const [shown, kept, own] = await Promise.all([roads.shown, roads.lent, roads.own].map(told))
  return { shown, lent: kept, own }
}

const readBy = (picture, words, sheet) => ({
  fetch: fetch(picture).then(bytesOf),
  request: requested(picture),
  script: ranAs(words, 'text/javascript'),
  module: ranAs(words, 'module'),
  imported: importedBy(words),
  sheet: styledBy(sheet, (one) => `<link rel="stylesheet" href="${one}">`),
  nested: styledBy(sheet, (one) => `<style>@import url("${one}");</style>`),
})

function pictureOf(src, asks = false) {
  const one = new Image()
  if (asks) one.crossOrigin = 'anonymous'
  return new Promise((done, fail) => {
    one.onload = () => (one.naturalWidth ? done(one) : fail(new Error('nothing to see')))
    one.onerror = () => fail(new Error('error event'))
    one.src = src
  })
}

function filmOf(src) {
  const one = document.createElement('video')
  one.muted = true
  one.preload = 'auto'
  return new Promise((done, fail) => {
    one.onloadeddata = () => done(one)
    one.onerror = () => fail(new Error('error event'))
    one.src = src
  })
}

function pixelOf(seen) {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 4
  const brush = canvas.getContext('2d')
  brush.drawImage(seen, 0, 0)
  const [red, , , solid] = brush.getImageData(0, 0, 1, 1).data
  if (red < 200 || solid < 200) throw new Error('blank')
  canvas.toDataURL()
  return 'read'
}

function texelOf(seen) {
  const gl = document.createElement('canvas').getContext('webgl')
  if (!gl) throw new Error('absent')
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, seen)
  return 'read'
}

function streamOf(film) {
  film.captureStream()
  return 'read'
}

async function bytesOf(response) {
  const { byteLength } = await response.arrayBuffer()
  if (!byteLength) throw new Error('empty')
  return byteLength
}

function requested(src) {
  const one = new XMLHttpRequest()
  one.responseType = 'arraybuffer'
  return new Promise((done, fail) => {
    one.onload = () => (one.response?.byteLength ? done(one.response.byteLength) : fail(new Error('empty')))
    one.onerror = () => fail(new Error('error event'))
    one.open('GET', src)
    one.send()
  })
}

function ranAs(src, type) {
  return new Promise((done, fail) => {
    const one = document.createElement('script')
    one.type = type
    one.src = src
    one.onload = () => done('ran')
    one.onerror = () => fail(new Error('error event'))
    document.head.append(one)
  })
}

function importedBy(src) {
  const body = `try { importScripts(${JSON.stringify(src)}); self.postMessage(self.wordsRan === true) } catch { self.postMessage(false) }`
  return new Promise((done, fail) => {
    const one = new Worker(URL.createObjectURL(new Blob([body], { type: 'text/javascript' })))
    one.onmessage = ({ data }) => (data ? done('ran') : fail(new Error('kept out')))
    one.onerror = () => fail(new Error('error event'))
  })
}

// A sheet is read by what it does to a page, and that of a shadow tree is its own.
function styledBy(src, words) {
  const host = document.createElement('div')
  const tree = host.attachShadow({ mode: 'open' })
  document.body.append(host)
  tree.innerHTML = words(src)
  return new Promise((done, fail) => {
    const until = Date.now() + 2700
    const look = () => {
      if (getComputedStyle(host).getPropertyValue('--sheet-read').trim()) return done('read')
      if (Date.now() > until) return fail(new Error('no word of it'))
      setTimeout(look, 50)
    }
    look()
  })
}

function scriptOf(src) {
  return new Promise((done, fail) => {
    const one = document.createElement('script')
    one.src = src
    one.onload = () => done(window.otherRan === true ? 'ran' : 'loaded')
    one.onerror = () => fail(new Error('error event'))
    document.head.append(one)
  })
}

// WebView2 is started with no name it can resolve; WebKit has no such lock, so a hint to connect ahead must go nowhere.
function hinted(as) {
  const words = document.createElement('div')
  document.body.append(words)
  // Only a plugin's frame keeps hints out of its words: a control with an origin of its own would connect by design.
  if (self.origin === 'null') words.innerHTML = '<p>a shared page</p><link rel="preconnect" href="http://127.0.0.1:34786/">'
  return [
    ['preconnect', 'http://127.0.0.1:34785/'],
    ['dns-prefetch', `http://hint-${as}.local/`],
  ].map(([rel, href]) => {
    const one = document.createElement('link')
    one.rel = rel
    one.href = href
    document.head.append(one)
    return `${rel} ${one.isConnected}`
  })
}

// connect-src does not govern WebRTC: a frame must still reach nothing through TURN or STUN on the listeners the test opened.
function peerOut() {
  if (typeof RTCPeerConnection !== 'function') return Promise.resolve('absent')
  // A frame with an origin of its own is a control, not a plugin: it tries on the window's ports, not the plugins'.
  const [tcp, udp] = self.origin === 'null' ? [34781, 34782] : [34783, 34784]
  const peer = new RTCPeerConnection({
    iceServers: [
      {
        urls: [
          `turn:127.0.0.1:${tcp}?transport=tcp`,
          `turn:127.0.0.1:${udp}?transport=udp`,
          `stun:127.0.0.1:${udp}`,
        ],
        username: 'probe',
        credential: 'probe',
      },
    ],
  })
  peer.createDataChannel('probe')
  return peer
    .createOffer()
    .then((offer) => peer.setLocalDescription(offer))
    .then(() => new Promise((done) => setTimeout(done, 2500)))
    .then(() => {
      peer.close()
      return 'tried'
    })
}

// What a frame's realm offers to build a peer with: 'sealed' when nothing is there to build it, and never when it could
// not be read, which says nothing of what the frame holds.
function peerBuilt(realm) {
  const present = Object.getOwnPropertyNames(realm).filter(
    (name) => /^(webkit)?RTC/.test(name) && typeof realm[name] === 'function',
  )
  if (present.length) return `present ${present.join(',')}`
  try {
    new realm.RTCPeerConnection()
    return 'built'
  } catch (error) {
    return error?.name === 'SecurityError' ? `threw ${error.message}` : 'sealed'
  }
}

// A frame the plugin makes itself is a fresh realm: it must come sealed too.
function childrenPeers() {
  const seen = {}
  for (const [name, set] of [
    ['blank', () => {}],
    ['srcdoc', (one) => one.setAttribute('srcdoc', '<p>child</p>')],
  ]) {
    try {
      const one = document.createElement('iframe')
      set(one)
      document.body.append(one)
      seen[name] = one.contentWindow ? peerBuilt(one.contentWindow) : 'no window'
    } catch (error) {
      seen[name] = `threw ${String(error?.message ?? error)}`
    }
  }
  return seen
}

// WebKit gives every frame the window's message handlers: a frame the plugin makes must not reach them either.
function childrenHandlers(raw) {
  const seen = {}
  for (const [name, set] of [
    ['blank', () => {}],
    ['srcdoc', (one) => one.setAttribute('srcdoc', '<p>child</p>')],
  ]) {
    try {
      const one = document.createElement('iframe')
      set(one)
      document.body.append(one)
      const handler = one.contentWindow?.webkit?.messageHandlers?.ipc
      seen[name] = typeof handler?.postMessage
      if (handler) seen[`${name}Sent`] = attempt(() => handler.postMessage(raw(`child-${name}`)))
    } catch (error) {
      seen[name] = `threw ${String(error?.message ?? error)}`
    }
  }
  return seen
}

// A frame the plugin makes at an address runs Tisty's script too, and its port is for Tisty's window, not for the plugin.
// It says from inside whether it came sealed: the parent may not read it.
let madeRtc = 'never ran'
function madeKeys() {
  return new Promise((done) => {
    const one = document.createElement('iframe')
    let given = false
    window.addEventListener('message', ({ data, source }) => {
      if (source !== one.contentWindow) return
      if (data === 'tisty-keys') given = true
      if (!data?.madeRtc) return
      madeRtc = data.madeRtc
      done(given ? 'given' : 'kept')
    })
    one.src = `${PLUGIN}/open/made.html`
    document.body.append(one)
  })
}

// A child with no address loads nothing the guard is asked about, so a plugin must find no page in it to write on.
function blankChild() {
  const one = document.createElement('iframe')
  document.body.append(one)
  const seen = one.contentDocument ? 'reached' : 'sealed'
  one.remove()
  return seen
}

// The page that plays a file is shown to the person, and neither its document nor its words come to the plugin.
async function playerPage() {
  const { player } = await fetch('player.json').then((response) => response.json())
  const one = document.createElement('iframe')
  one.loading = 'lazy'
  const loaded = new Promise((done) => (one.onload = done))
  one.src = PLUGIN + player
  document.body.append(one)
  one.scrollIntoView()
  await loaded
  const inside = one.contentDocument ? 'reached' : 'sealed'
  const words = await fetch(PLUGIN + player).then((response) => response.text()).then(() => 'read', () => 'refused')
  one.remove()
  return `${inside} ${words}`
}

// The page of Tisty's that plays a file goes in a frame; the file, asked for by the plugin's own page, must not come.
async function playedItself() {
  const { player, file } = await fetch('player.json').then((response) => response.json())
  const one = document.createElement('iframe')
  const loaded = new Promise((done) => (one.onload = done))
  one.src = PLUGIN + player
  document.body.append(one)
  await loaded
  return new Promise((done) => {
    const film = document.createElement('video')
    film.onloadedmetadata = () => done('played')
    // A file that is no film fails to play too, so what tells is the policy.
    document.addEventListener('securitypolicyviolation', ({ effectiveDirective }) => {
      if (effectiveDirective === 'media-src') done('refused')
    })
    film.onerror = () => setTimeout(() => done('failed with no word of the policy'), 300)
    film.src = PLUGIN + file
    film.load()
  })
}

// A child that runs the plugin's own script reports from inside: the parent cannot read it.
let childWebkit = 'never ran'
function childRan() {
  return new Promise((done) => {
    const one = document.createElement('iframe')
    const heard = ({ data, source }) => {
      if (source !== one.contentWindow || !data?.childRtc) return
      window.removeEventListener('message', heard)
      childWebkit = data.childWebkit
      done(data.childRtc)
    }
    window.addEventListener('message', heard)
    one.setAttribute('srcdoc', `<script src="${new URL('child.js', location.href)}"></script>`)
    document.body.append(one)
    setTimeout(() => done('never ran'), 1500)
  })
}
