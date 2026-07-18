const STEPS = [
  { key: 'intro', eyebrow: 'The shared problem', title: 'Alice wants to send Bob €20.', copy: 'Both systems need an agreed record of what happened. Who should maintain it?', action: 'Start lesson' },
  { key: 'bank', eyebrow: 'One official record', title: 'The bank updates the ledger it controls.', copy: 'Alice asks her bank to make the transfer. The bank checks it and records the new balances.', action: 'Try without a bank' },
  { key: 'nodes', eyebrow: 'Independent copies', title: 'Three nodes receive the same transfer.', copy: 'Without one official record keeper, each node checks the transfer and keeps its own copy.', action: 'Let miners compete' },
  { key: 'fork', eyebrow: 'Temporary disagreement', title: 'Two valid blocks appear at nearly the same time.', copy: 'Every node knows both branches, but messages arrived in a different order. Their selected tips briefly differ.', action: 'Add the next block' },
  { key: 'work', eyebrow: 'More accumulated work', title: 'Another valid block extends branch A.', copy: 'Branch A now contains more accumulated proof of work than branch B.', action: 'Apply the shared rules' },
  { key: 'converged', eyebrow: 'Decentralized agreement', title: 'Every node independently selects branch A.', copy: 'No manager chose for them. Each node validated the histories and applied the same selection rule.', action: 'Compare the trade-offs' },
  { key: 'compare', eyebrow: 'The honest conclusion', title: 'Neither system is free of trust or cost.', copy: 'A bank ledger and a public proof-of-work network place trust, control, and responsibility in different places.', action: 'Lesson complete' }
];

const TRADEOFFS = [
  ['Authority', 'An institution maintains the official record.', 'No single node owns the record; nodes validate independently.'],
  ['Trust', 'Institutions, regulation, identity checks, and legal recourse.', 'Public rules, software verification, incentives, and participating computation.'],
  ['Speed & resources', 'Usually faster with far less computation.', 'Consumes computation and gains confidence over multiple blocks.'],
  ['Privacy', 'Transfer details are generally restricted to involved institutions.', 'Public-chain history is broadly visible, though addresses may be pseudonymous.'],
  ['Corrections', 'Institutions can investigate or reverse some transfers.', 'Accepted history is intentionally difficult to change.']
];

let scenario = null;
let step = 0;
let loadingAttempts = 0;
let transitionLocked = false;

const byId = id => document.getElementById(id);
const nextButton = byId('next-button');
const previousButton = byId('previous-button');

function blockChip(label) {
  const branch = label.endsWith('B') ? 'branch-b' : 'branch-a';
  return `<span class="block-chip ${branch}">Block ${label}</span>`;
}

function renderNodes() {
  if (!scenario) return;
  const mode = STEPS[step].key;
  byId('node-grid').innerHTML = scenario.actors.map(actor => {
    const selection = scenario.node_selections.find(item => item.node_id === actor.id);
    let blocks = '<span class="block-chip branch-a">Transfer received</span>';
    let status = 'Checks its local copy';
    if (mode === 'fork') { blocks = `${blockChip('8A')}${blockChip('8B')}`; status = `Selected tip: ${selection.fork_tip}`; }
    if (mode === 'work') { blocks = `${blockChip('8A')}${blockChip('8B')}${blockChip('9A')}`; status = 'Validates missing ancestor and new block'; }
    if (mode === 'converged' || mode === 'compare') { blocks = `${blockChip('8A')}${blockChip('9A')}`; status = `Selected tip: ${selection.converged_tip}`; }
    return `<section class="node"><h3>${actor.label}</h3><p class="role">${actor.role.replaceAll('_', ' ')}</p><div>${blocks}</div><p>${status}</p></section>`;
  }).join('');
}

function render() {
  const current = STEPS[step];
  byId('step-count').textContent = `Step ${step + 1} of ${STEPS.length}`;
  byId('time-left').textContent = step === STEPS.length - 1 ? 'lesson complete' : `about ${Math.max(1, 5 - step)} minutes left`;
  byId('progress-fill').style.width = `${((step + 1) / STEPS.length) * 100}%`;
  byId('eyebrow').textContent = current.eyebrow;
  byId('step-title').textContent = current.title;
  byId('step-copy').textContent = current.copy;
  byId('timing-note').hidden = current.key !== 'fork';
  previousButton.disabled = step === 0;
  nextButton.textContent = current.action;
  nextButton.disabled = !scenario || step === STEPS.length - 1;

  const bankDone = step >= 1;
  byId('alice-balance').textContent = bankDone ? '€80' : '€100';
  byId('bob-balance').textContent = bankDone ? '€20' : '€0';
  byId('bank-ledger').querySelector('strong').textContent = bankDone ? 'Alice −€20 · Bob +€20' : 'Waiting for the transfer';

  const showPow = step >= 2;
  byId('pow-panel').style.opacity = showPow ? '1' : '.42';
  byId('work-meter').hidden = step < 4;
  byId('pow-decision').innerHTML = step >= 5
    ? '<strong>Who decides?</strong> Every node validates and applies the same rule. Confidence grows as more work is added.'
    : '<strong>Who decides?</strong> No single participant. Every node applies the same rules.';
  renderNodes();

  const comparing = current.key === 'compare';
  byId('comparison').hidden = !comparing;
  byId('workspace').hidden = comparing;
  byId('announcer').textContent = `${current.eyebrow}. ${current.title}`;
  if (step > 0) byId('step-title').focus();
}

function setError(message) {
  byId('load-status').hidden = true;
  byId('error-copy').textContent = message;
  byId('error-panel').hidden = false;
  nextButton.disabled = true;
}

function isValidScenario(data) {
  if (data?.schema_version !== 1 || !Array.isArray(data.actors) || !Array.isArray(data.node_selections)) return false;
  if (data.actors.length === 0 || data.node_selections.length !== data.actors.length) return false;
  const actorIds = new Set();
  for (const actor of data.actors) {
    if (!actor || typeof actor.id !== 'string' || typeof actor.label !== 'string' || typeof actor.role !== 'string' || actorIds.has(actor.id)) return false;
    actorIds.add(actor.id);
  }
  const selectionIds = new Set();
  for (const selection of data.node_selections) {
    if (!selection || !actorIds.has(selection.node_id) || selectionIds.has(selection.node_id)) return false;
    if (typeof selection.fork_tip !== 'string' || typeof selection.converged_tip !== 'string') return false;
    selectionIds.add(selection.node_id);
  }
  return selectionIds.size === actorIds.size;
}

async function loadScenario() {
  loadingAttempts += 1;
  byId('error-panel').hidden = true;
  byId('load-status').hidden = false;
  byId('load-status').textContent = 'Preparing network…';
  try {
    const response = await fetch('/api/lesson', { cache: 'no-store' });
    if (!response.ok) throw new Error('request');
    const data = await response.json();
    if (!isValidScenario(data)) throw new Error('schema');
    scenario = data;
    byId('load-status').textContent = 'Network ready.';
    render();
  } catch (error) {
    const repeated = loadingAttempts > 1;
    setError(error.message === 'schema'
      ? 'This lesson received an unsupported network example. Try again, or open the explorer instead.'
      : `${repeated ? 'The network example is still unavailable.' : 'Your progress is safe.'} Try loading it again, or open the explorer instead.`);
  }
}

function advance(delta) {
  if (transitionLocked) return;
  transitionLocked = true;
  step = Math.max(0, Math.min(STEPS.length - 1, step + delta));
  render();
  setTimeout(() => { transitionLocked = false; }, 250);
}

nextButton.addEventListener('click', () => advance(1));
previousButton.addEventListener('click', () => advance(-1));
byId('restart-button').addEventListener('click', () => {
  if (step === 0 || window.confirm('Restart the lesson from the beginning?')) { step = 0; render(); }
});
byId('retry-button').addEventListener('click', loadScenario);

document.querySelectorAll('[role="tab"]').forEach((tab, index, tabs) => {
  tab.addEventListener('click', () => selectTab(tab.id));
  tab.addEventListener('keydown', event => {
    if (!['ArrowLeft', 'ArrowRight'].includes(event.key)) return;
    event.preventDefault();
    const target = tabs[(index + (event.key === 'ArrowRight' ? 1 : tabs.length - 1)) % tabs.length];
    selectTab(target.id); target.focus();
  });
});

function selectTab(id) {
  const bankSelected = id === 'tab-bank';
  byId('tab-bank').setAttribute('aria-selected', String(bankSelected));
  byId('tab-pow').setAttribute('aria-selected', String(!bankSelected));
  byId('tab-bank').tabIndex = bankSelected ? 0 : -1;
  byId('tab-pow').tabIndex = bankSelected ? -1 : 0;
  if (matchMedia('(max-width: 767px)').matches) {
    byId('bank-panel').hidden = !bankSelected;
    byId('pow-panel').hidden = bankSelected;
  }
}

byId('tradeoff-list').innerHTML = TRADEOFFS.map(([name, bank, pow]) => `<section class="tradeoff"><h3>${name}</h3><p><strong>Bank:</strong> ${bank}</p><p><strong>PoW:</strong> ${pow}</p></section>`).join('');
byId('quiz').addEventListener('submit', event => {
  event.preventDefault();
  const data = new FormData(event.currentTarget);
  const correct = data.get('q1') === 'orders' && data.get('q2') === 'no' && data.get('q3') === 'tradeoff';
  const feedback = byId('quiz-feedback');
  feedback.className = `quiz-feedback ${correct ? 'success' : 'error'}`;
  feedback.textContent = correct ? 'You’ve got it: shared rules create agreement without making either system universally better.' : 'Not quite yet. Revisit how messages arrive, what validation does, and where each system places trust.';
});

matchMedia('(max-width: 767px)').addEventListener('change', event => {
  if (!event.matches) { byId('bank-panel').hidden = false; byId('pow-panel').hidden = false; }
  else selectTab(document.querySelector('[role="tab"][aria-selected="true"]').id);
});

render();
loadScenario();
