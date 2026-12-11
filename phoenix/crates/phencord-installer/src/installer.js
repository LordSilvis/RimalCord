let snapshot = null;
let latestReleaseUrl = '';
let selectedIdx = 0; // 0..installs.length-1, or installs.length for custom location
let customPath = '';
let mode = 'phoenix'; // 'phoenix' or 'classic'
let classicSnapshot = null;
let userPicked = false;

// no Phoenix but a classic Discord? open the classic tab by itself
function autoPick() {
  if (userPicked || mode !== 'phoenix' || !snapshot || !classicSnapshot) return;
  if (snapshot.installs.length === 0 && classicSnapshot.installs.length > 0) setMode('classic');
}

function currentInstalls() {
  return (mode === 'classic' ? classicSnapshot?.installs : snapshot?.installs) || [];
}

function send(obj) {
  window.ipc.postMessage(JSON.stringify(obj));
}

function selectedPath() {
  const installs = currentInstalls();
  if (selectedIdx < installs.length) {
    return installs[selectedIdx].path;
  }
  return mode === 'classic' ? '' : customPath.trim();
}

function updateButtons() {
  const hasTarget = !!selectedPath();
  const installs = currentInstalls();
  const cur = selectedIdx < installs.length ? installs[selectedIdx] : null;
  document.getElementById('installBtn').disabled = !hasTarget;
  document.getElementById('repairBtn').disabled = !hasTarget;
  document.getElementById('uninstallBtn').disabled = !hasTarget || (cur ? !cur.is_patched : false);
}

function renderList() {
  const list = document.getElementById('installList');
  const installs = currentInstalls();
  const frag = document.createDocumentFragment();

  if (installs.length === 0 && mode === 'classic') {
    const empty = document.createElement('div');
    empty.className = 'empty-note';
    empty.textContent = classicSnapshot
      ? 'No classic Discord found. Install Discord from discord.com first, open it once, then click Refresh.'
      : 'Looking for classic Discord...';
    frag.appendChild(empty);
  } else if (installs.length === 0) {
    const empty = document.createElement('div');
    empty.className = 'empty-note';
    empty.append('No Discord Phoenix installs found. Click ');
    const strong = document.createElement('strong');
    strong.textContent = 'Download Phoenix';
    empty.append(
      strong,
      ' below to fetch the official build from Discord, or enter a custom location.'
    );
    frag.appendChild(empty);
  }

  installs.forEach((inst, i) => {
    const row = document.createElement('div');
    row.className = selectedIdx === i ? 'install-row selected' : 'install-row';
    row.dataset.idx = String(i);

    const radioLine = document.createElement('div');
    radioLine.className = 'radio-line';

    const dot = document.createElement('span');
    dot.className = 'radio-dot';
    radioLine.appendChild(dot);

    const labelSpan = document.createElement('span');
    labelSpan.textContent = String(inst.label ?? '');
    radioLine.appendChild(labelSpan);

    if (inst.is_patched) {
      const badge = document.createElement('span');
      badge.className = 'badge-installed';
      badge.textContent = '[rimalcord Installed]';
      radioLine.appendChild(badge);
    }

    const pathDiv = document.createElement('div');
    pathDiv.className = 'install-path';
    pathDiv.textContent = String(inst.path ?? '');

    row.append(radioLine, pathDiv);
    row.addEventListener('click', () => {
      selectedIdx = i;
      renderList();
      updateButtons();
    });
    frag.appendChild(row);
  });

  if (mode === 'classic') {
    list.replaceChildren(frag);
    updateButtons();
    return;
  }

  const customIdx = installs.length;
  const customRow = document.createElement('div');
  customRow.className = selectedIdx === customIdx ? 'install-row selected' : 'install-row';
  customRow.dataset.idx = String(customIdx);

  const customRadioLine = document.createElement('div');
  customRadioLine.className = 'radio-line';

  const customDot = document.createElement('span');
  customDot.className = 'radio-dot';
  const customLabel = document.createElement('span');
  customLabel.textContent = 'Custom Install Location';
  customRadioLine.append(customDot, customLabel);
  customRow.appendChild(customRadioLine);

  let customInp = null;
  if (selectedIdx === customIdx) {
    customInp = document.createElement('input');
    customInp.className = 'custom-input';
    customInp.id = 'customInput';
    customInp.type = 'text';
    const os = snapshot?.os;
    customInp.placeholder = os === 'windows' ? 'C:\\Users\\you\\AppData\\Local\\Discord\\...\\DiscordPhoenix.exe' : os === 'linux' ? '~/.local/opt/discord-phoenix/bin/DiscordDevelopment' : '/Applications/Discord Development.app';
    customInp.value = customPath;
    customInp.addEventListener('input', () => {
      customPath = customInp.value;
      updateButtons();
    });
    customRow.appendChild(customInp);
  }

  customRow.addEventListener('click', (e) => {
    if (e.target && e.target.id === 'customInput') return;
    selectedIdx = customIdx;
    renderList();
    updateButtons();
  });
  frag.appendChild(customRow);

  list.replaceChildren(frag);
  if (customInp) {
    customInp.focus();
  }
  updateButtons();
}

function openModal({ title, msg, extra, kind, busy, launchPath, releaseUrl, confirm }) {
  const bd = document.getElementById('modalBackdrop');
  const t = document.getElementById('modalTitle');
  const m = document.getElementById('modalMsg');
  const ex = document.getElementById('modalExtra');
  const sp = document.getElementById('modalSpinner');
  const acts = document.getElementById('modalActions');

  t.textContent = title;
  t.className = 'modal-title' + (kind === 'err' ? ' err' : kind === 'ok' ? ' ok' : '');
  m.textContent = msg || '';
  sp.style.display = busy ? 'block' : 'none';

  if (extra) {
    ex.textContent = extra;
    ex.style.display = 'block';
  } else {
    ex.style.display = 'none';
  }

  acts.replaceChildren();
  if (!busy) {
    if (launchPath) {
      const lbtn = document.createElement('button');
      lbtn.className = 'btn-secondary';
      lbtn.style.background = 'var(--green)';
      lbtn.style.color = 'var(--bg-dim)';
      lbtn.style.borderColor = 'var(--green)';
      lbtn.textContent = 'Launch rimalcord';
      lbtn.onclick = () => send({ action: 'launch', path: launchPath, safe: false });
      acts.appendChild(lbtn);
    }
    if (releaseUrl) {
      const rbtn = document.createElement('button');
      rbtn.className = 'btn-secondary';
      rbtn.style.background = 'var(--yellow)';
      rbtn.style.color = 'var(--bg-dim)';
      rbtn.style.borderColor = 'var(--yellow)';
      rbtn.textContent = 'Open Release Page';
      rbtn.onclick = () => send({ action: 'open_url', url: releaseUrl });
      acts.appendChild(rbtn);
    }
    if (confirm) {
      const cbtn = document.createElement('button');
      cbtn.className = 'btn-secondary';
      cbtn.style.background = 'var(--red)';
      cbtn.style.color = '#fff';
      cbtn.style.borderColor = 'var(--red)';
      cbtn.textContent = confirm.label;
      cbtn.onclick = confirm.run;
      acts.appendChild(cbtn);
    }
    const closeBtn = document.createElement('button');
    closeBtn.className = 'btn-secondary';
    closeBtn.textContent = confirm ? 'Cancel' : 'Close';
    closeBtn.onclick = () => bd.classList.remove('open');
    acts.appendChild(closeBtn);
  }
  bd.classList.add('open');
}

window.__phencordEvent = function(evt) {
  if (evt.type === 'busy') {
    openModal({ title: 'Please Wait...', msg: evt.label, busy: true });
    return;
  }
  if (evt.type === 'engine_state') {
    engineInstalled = !!evt.installed;
    const b = document.getElementById('engineBtn');
    paintEngine();
    return;
  }
  if (evt.type === 'snapshot') {
    snapshot = evt.data;
    // version, build and system, so you always see exactly which installer you have
    const build = snapshot.build && snapshot.build !== 'unknown' ? ` · build ${snapshot.build}` : '';
    document.getElementById('installerVer').textContent = `Installer v${snapshot.version}${build} (${snapshot.os}/${snapshot.arch})`;
    if (mode === 'phoenix' && snapshot.installs.length > 0 && selectedIdx > snapshot.installs.length) {
      selectedIdx = 0;
    }
    document.getElementById('phoenixBtn').style.display = mode === 'classic' ? 'none' : '';
    paintEngine();
    renderList();
    autoPick();
    return;
  }
  if (evt.type === 'classic_snapshot') {
    classicSnapshot = evt.data;
    autoPick();
    if (mode === 'classic') {
      if (selectedIdx >= classicSnapshot.installs.length) selectedIdx = 0;
      renderList();
    }
    return;
  }
  if (evt.type === 'update') {
    const d = evt.data;
    const el = document.getElementById('releaseStatus');
    const latest = String(d.latest ?? '');
    latestReleaseUrl = typeof d.url === 'string' ? d.url : '';
    if (d.has_update) {
      const strong = document.createElement('strong');
      strong.className = 'tag-yellow';
      strong.textContent = `v${latest}`;
      const btn = document.createElement('button');
      btn.className = 'update-btn';
      btn.type = 'button';
      if (d.can_self_update) {
        btn.textContent = 'Update Installer';
        btn.onclick = () => send({ action: 'self_update' });
      } else {
        btn.textContent = 'Download Update';
        btn.onclick = () => {
          if (latestReleaseUrl) send({ action: 'open_url', url: latestReleaseUrl });
        };
      }
      el.replaceChildren('Latest rimalcord: ', strong, btn);
    } else {
      const span = document.createElement('span');
      span.className = 'tag-green';
      span.textContent = '(Up to date)';
      el.replaceChildren(`Latest rimalcord: v${latest} `, span);
    }
    return;
  }
  if (evt.type === 'update_err') {
    // say what happened instead of a vague "Local Dev Build", and let people try again
    const el = document.getElementById('releaseStatus');
    const span = document.createElement('span');
    span.className = 'tag-yellow';
    span.textContent = "Couldn't check for updates";
    span.title = String(evt.message || '');
    const retry = document.createElement('button');
    retry.className = 'update-btn';
    retry.type = 'button';
    retry.textContent = 'Try again';
    retry.onclick = () => {
      el.textContent = 'Checking latest rimalcord build...';
      send({ action: 'check_update' });
    };
    el.replaceChildren(span, retry);
    return;
  }
  if (evt.type === 'sigscan') {
    const s = evt.data;
    const lines = [
      `Format:      ${s.format} / ${s.arch} (${s.function_count} functions)`,
      `access_gate: ${s.access_gate_ok ? 'OK' : 'FAIL'} - ${s.access_gate_detail}`,
      `mana_theme:  ${s.mana_theme_ok ? 'OK' : 'FAIL'} - ${s.mana_theme_detail}`,
      `gateway:     ${s.gateway_ok ? 'OK' : 'FAIL'} - ${s.gateway_detail}`,
      `settings:    ${s.settings_ok ? 'OK' : 'FAIL'} - ${s.settings_detail}`,
    ].join('\n');
    openModal({
      title: 'Compatibility Check',
      msg: s.access_gate_ok && s.mana_theme_ok ? 'This Discord Phoenix build is compatible with rimalcord.' : 'Some signatures did not match.',
      extra: lines,
      kind: s.access_gate_ok && s.mana_theme_ok ? 'ok' : 'err'
    });
    return;
  }
  if (evt.type === 'modal_success') {
    openModal({
      title: evt.title,
      msg: evt.message,
      extra: evt.extra,
      kind: 'ok',
      launchPath: evt.launch_path
    });
    return;
  }
  if (evt.type === 'modal_error') {
    openModal({
      title: evt.title || 'Oh No :(',
      msg: evt.message,
      kind: 'err',
      releaseUrl: evt.offer_release_url ? latestReleaseUrl : ''
    });
  }
};

function classicInstall() {
  const inst = currentInstalls()[selectedIdx];
  if (inst) send({ action: 'classic_install', path: inst.path, flatpak: !!inst.is_flatpak });
}

document.getElementById('refreshBtn').addEventListener('click', () => send({ action: mode === 'classic' ? 'classic_init' : 'init' }));
// on Windows the new engine (built on Sunbird) is the main RimalCord for Phoenix now; the old one stays one click away
const newMain = () => mode !== 'classic' && snapshot && snapshot.os === 'windows';
document.getElementById('installBtn').addEventListener('click', () => {
  if (mode === 'classic') return classicInstall();
  if (newMain()) return send({ action: 'engine_install' });
  const p = selectedPath();
  if (p) send({ action: 'install', path: p, repair: false });
});
document.getElementById('repairBtn').addEventListener('click', () => {
  if (mode === 'classic') return classicInstall();
  const p = selectedPath();
  if (p) send({ action: 'install', path: p, repair: true });
});
document.getElementById('uninstallBtn').addEventListener('click', () => {
  if (newMain() && engineInstalled) return send({ action: 'engine_uninstall' });
  const p = selectedPath();
  if (!p) return;
  send(mode === 'classic' ? { action: 'classic_uninstall', path: p } : { action: 'uninstall', path: p });
});

function setMode(next) {
  mode = next;
  selectedIdx = 0;
  const classic = mode === 'classic';
  document.getElementById('tabPhoenix').classList.toggle('active', !classic);
  document.getElementById('tabClassic').classList.toggle('active', classic);
  document.getElementById('modeChip').textContent = classic ? 'Classic Discord' : 'Discord Phoenix';
  document.getElementById('cardTitle').textContent = classic ? 'Select a Discord Install' : 'Select a Discord Phoenix Install';
  document.getElementById('phoenixBtn').style.display = classic ? 'none' : '';
  paintEngine();
  if (classic) {
    document.getElementById('repairBtn').style.display = '';
    document.getElementById('installBtn').lastChild.textContent = 'Install';
  }
  document.body.classList.toggle('classic', classic);
  if (classic) send({ action: 'classic_init' });
  renderList();
}
document.getElementById('purgeLink').addEventListener('click', () => {
  openModal({
    title: 'Remove everything?',
    msg: 'This takes rimalcord out of every Discord on this computer and deletes all of its data: settings, themes, plugins, logs, the downloaded Phoenix build and the Start Menu entry. Your Discord itself stays.',
    kind: 'err',
    confirm: { label: 'Yes, remove everything', run: () => send({ action: 'remove_everything' }) },
  });
});
document.getElementById('tabPhoenix').addEventListener('click', () => { userPicked = true; setMode('phoenix'); });
document.getElementById('tabClassic').addEventListener('click', () => { userPicked = true; setMode('classic'); });
document.getElementById('phoenixBtn').addEventListener('click', () => send({ action: 'download_phoenix' }));
// the new Phoenix engine (built on Sunbird): its own launcher, fetched from rimals.wtf
let engineInstalled = false;
document.getElementById('engineBtn').addEventListener('click', () => {
  const p = selectedPath();
  openModal({
    title: 'Use the old engine?',
    msg: 'The old engine (Phencord) is the first RimalCord for Phoenix. The new one works better, so only use this if the new one does not start for you. It goes into the Discord picked on the left. Remove the new engine first, so only one runs.',
    confirm: { label: 'Install old engine', run: () => p && send({ action: 'install', path: p, repair: false }) },
  });
});
// the labels: on Windows "Install" is the new engine, the extra button the old one
function paintEngine() {
  const main = newMain();
  const btn = document.getElementById('engineBtn');
  btn.lastChild.textContent = 'Old engine';
  btn.querySelector('.beta-tag').textContent = 'old';
  btn.style.display = main ? '' : 'none';
  document.getElementById('repairBtn').style.display = main ? 'none' : '';
  document.getElementById('installBtn').lastChild.textContent = main ? (engineInstalled ? 'Reinstall' : 'Install') : 'Install';
}
document.getElementById('sigscanLink').addEventListener('click', () => {
  const p = selectedPath();
  if (p) send({ action: 'scan', path: p });
});
document.getElementById('launchLink').addEventListener('click', () => {
  const p = selectedPath();
  if (p) send({ action: 'launch', path: p, safe: false });
});
document.getElementById('safeLink').addEventListener('click', () => {
  const p = selectedPath();
  if (p) send({ action: 'launch', path: p, safe: true });
});

window.addEventListener('keydown', (e) => {
  const isMac = snapshot ? snapshot.os === 'macos' : /Mac/i.test(navigator.platform || '');
  if (!isMac || !e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return;
  const key = (e.key || '').toLowerCase();
  const isNonAsciiChar = key.length === 1 && key.charCodeAt(0) >= 128;
  const isQuitKey =
    key === 'q' ||
    key === 'w' ||
    (isNonAsciiChar && (e.code === 'KeyQ' || e.code === 'KeyW'));
  if (isQuitKey) {
    e.preventDefault();
    send({ action: 'quit' });
  }
});

send({ action: 'init' });
send({ action: 'classic_init' });
send({ action: 'check_update' });
