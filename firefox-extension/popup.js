/**
 * Popup script for HTTP Signature Verifier extension
 * Displays current verification status and complete history with detailed steps
 */

// Tab management
document.querySelectorAll('.tab').forEach(tab => {
  tab.addEventListener('click', () => {
    const tabName = tab.dataset.tab;

    // Update tab buttons
    document.querySelectorAll('.tab').forEach(t => t.classList.remove('active'));
    tab.classList.add('active');

    // Show/hide tab content
    document.getElementById('current-tab').style.display = tabName === 'current' ? 'block' : 'none';
    document.getElementById('history-tab').style.display = tabName === 'history' ? 'block' : 'none';

    // Load history when switching to history tab
    if (tabName === 'history') {
      loadHistory();
    }
  });
});

// Clear history button
document.getElementById('clear-history').addEventListener('click', async () => {
  if (confirm('Clear all verification history?')) {
    try {
      // Clear from storage
      await browser.storage.local.set({ 'verification_history': [] });
      console.log('[Popup] History cleared from storage');
      loadHistory();
    } catch (error) {
      console.error('[Popup] Error clearing history:', error);
      alert('Error clearing history: ' + error.message);
    }
  }
});

/**
 * Display current tab verification result
 */
async function displayCurrentResult() {
  const tabs = await browser.tabs.query({ active: true, currentWindow: true });
  if (!tabs || tabs.length === 0) {
    console.log('[Popup] No active tabs found');
    return;
  }

  const tabId = tabs[0].id;
  const url = tabs[0].url;

  const statusEl = document.getElementById('status');
  const detailsEl = document.getElementById('details');

  console.log('[Popup] Requesting verification result for tab:', tabId, 'URL:', url);

  let result;
  try {
    // Use browser.storage (works across all Firefox versions)
    const storage = await browser.storage.local.get(`verification_${tabId}`);
    result = storage[`verification_${tabId}`];
    console.log('[Popup] Got result from storage:', result ? 'found' : 'not found');
  } catch (error) {
    console.error('[Popup] Error getting verification result:', error);
    statusEl.className = 'status failed';
    statusEl.innerHTML = `
      <div class="status-icon">❌</div>
      <div>
        <div>Error loading verification data</div>
        <div class="url">${escapeHtml(error.message)}</div>
      </div>
    `;
    detailsEl.innerHTML = '';
    return;
  }

  if (!result) {
    statusEl.className = 'status pending';
    statusEl.innerHTML = `
      <div class="status-icon">⏳</div>
      <div>
        <div>No verification data available</div>
        <div class="url">${escapeHtml(url)}</div>
        <div style="font-size: 10px; margin-top: 4px;">Tab ID: ${tabId}</div>
      </div>
    `;
    detailsEl.innerHTML = '';
    return;
  }

  // Display status
  if (result.verified) {
    statusEl.className = 'status verified';
    statusEl.innerHTML = `
      <div class="status-icon">✅</div>
      <div>
        <div>Signature Verified Successfully</div>
        <div class="url">${escapeHtml(result.url)}</div>
      </div>
    `;
  } else {
    statusEl.className = 'status failed';
    statusEl.innerHTML = `
      <div class="status-icon">❌</div>
      <div>
        <div>Verification Failed</div>
        <div class="url">${escapeHtml(result.url)}</div>
      </div>
    `;
  }

  // Display details and steps
  let detailsHtml = '';

  // Show verification steps
  if (result.steps && result.steps.length > 0) {
    detailsHtml += '<div class="detail-section"><h3>Verification Steps</h3>';
    detailsHtml += '<div class="step-list">';
    detailsHtml += result.steps.map(step => renderStep(step)).join('');
    detailsHtml += '</div></div>';
  }

  // Show errors if any
  if (result.errors && result.errors.length > 0) {
    detailsHtml += `
      <div class="detail-section">
        <h3>Errors</h3>
        <ul class="error-list">
          ${result.errors.map(err => `<li>${escapeHtml(err)}</li>`).join('')}
        </ul>
      </div>
    `;
  }

  // Show verification details
  if (result.details && Object.keys(result.details).length > 0) {
    detailsHtml += '<div class="detail-section"><h3>Details</h3>';
    Object.entries(result.details).forEach(([key, value]) => {
      detailsHtml += `
        <div class="detail-item">
          <div class="detail-label">${escapeHtml(key)}</div>
          <div class="detail-value">${escapeHtml(String(value))}</div>
        </div>
      `;
    });
    detailsHtml += '</div>';
  }

  // Show duration
  if (result.duration) {
    detailsHtml += `
      <div class="detail-section">
        <h3>Performance</h3>
        <div class="detail-item">
          <div class="detail-label">Duration</div>
          <div class="detail-value">${result.duration}ms</div>
        </div>
      </div>
    `;
  }

  detailsEl.innerHTML = detailsHtml;
}

/**
 * Load and display verification history
 */
async function loadHistory() {
  const historyEl = document.getElementById('history-list');

  let history = [];
  try {
    // Use browser.storage (works across all Firefox versions)
    const storage = await browser.storage.local.get('verification_history');
    history = storage.verification_history || [];
    console.log('[Popup] Got history from storage:', history.length, 'items');
  } catch (error) {
    console.error('[Popup] Error getting history:', error);
    historyEl.innerHTML = `
      <div class="empty-state">
        <div class="empty-state-icon">❌</div>
        <div>Error loading history</div>
        <div style="margin-top: 8px; font-size: 11px;">
          ${escapeHtml(error.message)}
        </div>
      </div>
    `;
    return;
  }

  if (history.length === 0) {
    historyEl.innerHTML = `
      <div class="empty-state">
        <div class="empty-state-icon">📝</div>
        <div>No verification history yet</div>
        <div style="margin-top: 8px; font-size: 11px;">
          Navigate to a site with HTTP signatures to see verification details here
        </div>
      </div>
    `;
    return;
  }

  historyEl.innerHTML = history.map((item, index) => {
    const timestamp = new Date(item.timestamp);
    const timeStr = timestamp.toLocaleTimeString();
    const dateStr = timestamp.toLocaleDateString();

    return `
      <div class="history-item" data-index="${index}">
        <div class="history-header">
          <div class="history-url" title="${escapeHtml(item.url)}">
            ${escapeHtml(item.url)}
          </div>
          <div class="history-meta">
            <span class="history-status ${item.verified ? 'verified' : 'failed'}">
              ${item.verified ? '✅ Verified' : '❌ Failed'}
            </span>
            <span>${timeStr}</span>
            <span>${item.duration}ms</span>
            <span class="expand-icon">▶</span>
          </div>
        </div>
        <div class="history-details">
          ${renderHistoryDetails(item)}
        </div>
      </div>
    `;
  }).join('');

  // Add click handlers for expansion
  document.querySelectorAll('.history-header').forEach(header => {
    header.addEventListener('click', () => {
      header.parentElement.classList.toggle('expanded');
    });
  });
}

/**
 * Render detailed history item
 */
function renderHistoryDetails(item) {
  let html = '';

  // Verification steps
  if (item.steps && item.steps.length > 0) {
    html += '<div class="detail-section"><h3>Verification Steps</h3>';
    html += '<div class="step-list">';
    html += item.steps.map(step => renderStep(step)).join('');
    html += '</div></div>';
  }

  // Errors
  if (item.errors && item.errors.length > 0) {
    html += `
      <div class="detail-section">
        <h3>Errors</h3>
        <ul class="error-list">
          ${item.errors.map(err => `<li>${escapeHtml(err)}</li>`).join('')}
        </ul>
      </div>
    `;
  }

  // Details
  if (item.details && Object.keys(item.details).length > 0) {
    html += '<div class="detail-section"><h3>Details</h3>';
    Object.entries(item.details).forEach(([key, value]) => {
      html += `
        <div class="detail-item">
          <div class="detail-label">${escapeHtml(key)}</div>
          <div class="detail-value">${escapeHtml(String(value))}</div>
        </div>
      `;
    });
    html += '</div>';
  }

  return html;
}

/**
 * Render a single verification step
 */
function renderStep(step) {
  const icon = {
    success: '✓',
    failed: '✗',
    pending: '⋯'
  }[step.status] || '•';

  let detailsHtml = '';
  if (step.details && Object.keys(step.details).length > 0) {
    detailsHtml = '<div class="step-details">';
    detailsHtml += Object.entries(step.details)
      .map(([key, value]) => {
        if (typeof value === 'object') {
          return `${key}: ${JSON.stringify(value)}`;
        }
        return `${key}: ${escapeHtml(String(value))}`;
      })
      .join('<br>');
    detailsHtml += '</div>';
  }

  return `
    <div class="step ${step.status}">
      <div class="step-icon">${icon}</div>
      <div class="step-content">
        <div class="step-name">${escapeHtml(step.name)}</div>
        ${detailsHtml}
      </div>
      <div class="step-time">+${step.timestamp}ms</div>
    </div>
  `;
}

/**
 * Escape HTML special characters
 */
function escapeHtml(text) {
  const div = document.createElement('div');
  div.textContent = text;
  return div.innerHTML;
}

// Load current result when popup opens
document.addEventListener('DOMContentLoaded', () => {
  displayCurrentResult();
});

// Listen for verification updates
browser.runtime.onMessage.addListener((message) => {
  if (message.type === 'verification-updated') {
    displayCurrentResult();
  }
});
