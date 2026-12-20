import { ChronosEngine } from './utils/engine';

interface Message {
  role: 'user' | 'assistant';
  content: string;
  type?: 'text' | 'math' | 'error';
}

export class App {
  private engine: ChronosEngine;
  private messages: Message[] = [];
  private rootEl: HTMLElement | null = null;
  private messagesEl: HTMLElement | null = null;
  private inputEl: HTMLTextAreaElement | null = null;
  private sendBtn: HTMLButtonElement | null = null;
  private isLoading = false;

  constructor() {
    this.engine = new ChronosEngine();
  }

  mount(root: HTMLElement) {
    this.rootEl = root;
    root.innerHTML = this.render();
    this.bindElements();
    this.scrollToBottom();
    this.inputEl?.focus();
  }

  private render(): string {
    return `
      <div class="chat-app">
        <header class="chat-header">
          <div class="header-left">
            <svg class="logo" viewBox="0 0 32 32" fill="none" xmlns="http://www.w3.org/2000/svg">
              <rect width="32" height="32" rx="6" fill="currentColor" opacity="0.1"/>
              <path d="M8 16L14 22L24 10" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>
              <circle cx="16" cy="16" r="6" stroke="currentColor" stroke-width="1.5"/>
            </svg>
            <h1>Chronos</h1>
            <span class="subtitle">Zero-cost in-browser math AI</span>
          </div>
          <div class="header-right">
            <button class="btn btn-ghost" id="clear-btn" title="New chat">New Chat</button>
            <button class="btn btn-ghost" id="theme-btn" title="Toggle theme">🌙</button>
          </div>
        </header>

        <main class="chat-main" id="chat-main">
          <div class="messages-container" id="messages-container">
            <div class="messages" id="messages">
              ${this.messages.map(m => this.renderMessage(m)).join('')}
              ${this.messages.length === 0 ? this.renderWelcome() : ''}
            </div>
          </div>

          <div class="input-area" id="input-area">
            <div class="input-wrapper">
              <textarea
                id="chat-input"
                class="chat-input"
                placeholder="Ask me anything — differentiate x^2, integrate sin(x), prove (a+b)^2 = a^2+2ab+b^2, simplify 2x+3x..."
                rows="1"
                spellcheck="false"
              ></textarea>
              <button class="send-btn" id="send-btn" aria-label="Send">
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <line x1="22" y1="2" x2="11" y2="13"/>
                  <polygon points="22 2 15 22 11 13 2 9 22 2"/>
                </svg>
              </button>
            </div>
            <div class="input-hint">Press <kbd>Enter</kbd> to send, <kbd>Shift+Enter</kbd> for new line</div>
          </div>
        </main>
      </div>
    `;
  }

  private renderWelcome(): string {
    return `
      <div class="welcome">
        <svg class="welcome-icon" viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg">
          <rect width="64" height="64" rx="12" fill="currentColor" opacity="0.1"/>
          <path d="M16 32L28 44L48 20" stroke="currentColor" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>
          <circle cx="32" cy="32" r="12" stroke="currentColor" stroke-width="2"/>
        </svg>
        <h2>Welcome to Chronos</h2>
        <p>Your zero-cost, in-browser AI for mathematical proofs and reasoning</p>
        <div class="examples">
          <button class="example-chip" data-q="differentiate x^2 + 2x + 1">d/dx (x² + 2x + 1)</button>
          <button class="example-chip" data-q="integrate sin(x) from 0 to pi">∫₀^π sin(x) dx</button>
          <button class="example-chip" data-q="prove (a+b)^2 = a^2 + 2ab + b^2">Prove (a+b)² = a²+2ab+b²</button>
          <button class="example-chip" data-q="simplify (x+1)^2 - (x-1)^2">Simplify (x+1)² - (x-1)²</button>
          <button class="example-chip" data-q="solve x^2 - 5x + 6 = 0">Solve x² - 5x + 6 = 0</button>
          <button class="example-chip" data-q="taylor series of e^x at 0">Taylor series of eˣ at 0</button>
        </div>
      </div>
    `;
  }

  private renderMessage(msg: Message): string {
    const time = new Date().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    const isUser = msg.role === 'user';
    const bubbleClass = isUser ? 'user' : 'assistant';
    const avatar = isUser ? '🧑' : '🤖';
    const name = isUser ? 'You' : 'Chronos';

    let content = msg.content;
    if (msg.type === 'math') {
      content = `<pre class="math-result">${this.escapeHtml(msg.content)}</pre>`;
    } else if (msg.type === 'error') {
      content = `<pre class="error-result">${this.escapeHtml(msg.content)}</pre>`;
    }

    return `
      <div class="message ${bubbleClass}">
        <div class="message-avatar">${avatar}</div>
        <div class="message-content">
          <div class="message-header">
            <span class="message-name">${name}</span>
            <span class="message-time">${time}</span>
          </div>
          <div class="message-bubble">
            ${content}
          </div>
        </div>
      </div>
    `;
  }

  private bindElements() {
    if (!this.rootEl) return;

    this.messagesEl = this.rootEl.querySelector('#messages') as HTMLElement;
    this.inputEl = this.rootEl.querySelector('#chat-input') as HTMLTextAreaElement;
    this.sendBtn = this.rootEl.querySelector('#send-btn') as HTMLButtonElement;

    // Send button
    this.sendBtn?.addEventListener('click', () => this.send());

    // Input handling
    this.inputEl?.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        this.send();
      }
    });

    // Auto-resize textarea
    this.inputEl?.addEventListener('input', () => this.autoResize());

    // Clear chat
    this.rootEl.querySelector('#clear-btn')?.addEventListener('click', () => this.clearChat());

    // Theme toggle
    this.rootEl.querySelector('#theme-btn')?.addEventListener('click', () => this.toggleTheme());

    // Example chips
    this.rootEl.querySelectorAll('.example-chip').forEach(chip => {
      chip.addEventListener('click', () => {
        const q = chip.getAttribute('data-q');
        if (q && this.inputEl) {
          this.inputEl.value = q;
          this.autoResize();
          this.send();
        }
      });
    });

    // Initialize theme
    this.initTheme();
  }

  private async send() {
    const input = this.inputEl?.value.trim();
    if (!input || this.isLoading) return;

    this.isLoading = true;
    this.addMessage({ role: 'user', content: input });
    this.inputEl!.value = '';
    this.autoResize();
    this.setLoading(true);

    try {
      // Try natural language first (handles all modes)
      const result = await this.engine.naturalLanguage(input);

      if (result.success) {
        const output = this.formatResult(result);
        this.addMessage({ role: 'assistant', content: output, type: 'math' });
      } else {
        this.addMessage({ role: 'assistant', content: result.error || 'Failed to process', type: 'error' });
      }
    } catch (error) {
      this.addMessage({ role: 'assistant', content: error instanceof Error ? error.message : 'Unknown error', type: 'error' });
    } finally {
      this.isLoading = false;
      this.setLoading(false);
      this.inputEl?.focus();
    }
  }

  private formatResult(result: any): string {
    if (result.chronos_command) {
      return `**Command:** \`${result.chronos_command}\`\n\n**Result:**\n\`\`\`\n${result.output || result.value || 'Done'}\n\`\`\``;
    }
    return result.output || result.value || JSON.stringify(result, null, 2);
  }

  private addMessage(msg: Message) {
    this.messages.push(msg);
    if (this.messagesEl) {
      // Remove welcome if present
      const welcome = this.messagesEl.querySelector('.welcome');
      if (welcome) welcome.remove();

      const msgEl = document.createElement('div');
      msgEl.className = `message ${msg.role}`;
      msgEl.innerHTML = this.renderMessage(msg).replace(/^<div class="message [^"]+">|<\/div>$/g, '');
      this.messagesEl.appendChild(msgEl);
      this.scrollToBottom();
    }
  }

  private setLoading(loading: boolean) {
    this.isLoading = loading;
    if (this.sendBtn) {
      this.sendBtn.disabled = loading;
      this.sendBtn.innerHTML = loading
        ? '<div class="spinner"></div>'
        : '<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/></svg>';
    }
    if (this.inputEl) {
      this.inputEl.disabled = loading;
      this.inputEl.placeholder = loading ? 'Thinking...' : 'Ask me anything...';
    }
  }

  private scrollToBottom() {
    this.messagesEl?.scrollTo({ top: this.messagesEl.scrollHeight, behavior: 'smooth' });
  }

  private autoResize() {
    if (!this.inputEl) return;
    this.inputEl.style.height = 'auto';
    this.inputEl.style.height = Math.min(this.inputEl.scrollHeight, 150) + 'px';
  }

  private clearChat() {
    this.messages = [];
    if (this.messagesEl) {
      this.messagesEl.innerHTML = this.renderWelcome();
      this.bindExampleChips();
    }
    this.inputEl?.focus();
  }

  private bindExampleChips() {
    this.rootEl?.querySelectorAll('.example-chip').forEach(chip => {
      chip.addEventListener('click', () => {
        const q = chip.getAttribute('data-q');
        if (q && this.inputEl) {
          this.inputEl.value = q;
          this.autoResize();
          this.send();
        }
      });
    });
  }

  private toggleTheme() {
    const current = document.documentElement.getAttribute('data-theme');
    const next = current === 'dark' ? 'light' : 'dark';
    document.documentElement.setAttribute('data-theme', next);
    localStorage.setItem('theme', next);
  }

  private initTheme() {
    const saved = localStorage.getItem('theme');
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    const theme = saved || (prefersDark ? 'dark' : 'light');
    document.documentElement.setAttribute('data-theme', theme);
  }

  private escapeHtml(text: string): string {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
  }
}