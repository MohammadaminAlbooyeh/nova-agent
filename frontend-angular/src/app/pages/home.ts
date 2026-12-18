import { Component, ElementRef, computed, effect, inject, signal, viewChild } from '@angular/core';
import {
  LucideBookmark,
  LucideBookmarkCheck,
  LucideChevronLeft,
  LucideMoreHorizontal,
  LucidePaperclip,
  LucideArrowUp,
  LucideFileText,
  LucideGlobe,
  LucideListChecks,
  LucideSparkles,
} from '@lucide/angular';
import { AgentIcon } from '../components/agent-icon';
import { AgentStatus, CompanionPanel } from '../components/companion-panel';
import { errorMessage } from '../core/api.service';
import { AgentService } from '../core/agent.service';

interface Message {
  role: 'user' | 'agent';
  text: string;
  ok?: boolean;
}

@Component({
  selector: 'app-home-page',
  imports: [
    AgentIcon,
    CompanionPanel,
    LucideBookmark,
    LucideBookmarkCheck,
    LucideChevronLeft,
    LucideMoreHorizontal,
    LucidePaperclip,
    LucideArrowUp,
    LucideFileText,
    LucideGlobe,
    LucideListChecks,
    LucideSparkles,
  ],
  template: `
    <div class="today-layout">
      <section class="chat-column" aria-label="Conversation">
        <header class="chat-topbar">
          <div class="chat-topbar__title">
            @if (messages().length > 0) {
              <button class="btn-icon" type="button" aria-label="New chat" title="New chat" (click)="newChat()">
                <svg lucideChevronLeft [size]="17"></svg>
              </button>
            }
            <h1>{{ title() }}</h1>
          </div>
          <div class="chat-topbar__actions">
            <button
              class="btn-icon"
              type="button"
              aria-label="Bookmark this conversation"
              title="Bookmark this conversation"
              [attr.aria-pressed]="bookmarked()"
              (click)="bookmarked.set(!bookmarked())"
            >
              @if (bookmarked()) {
                <svg lucideBookmarkCheck [size]="17"></svg>
              } @else {
                <svg lucideBookmark [size]="17"></svg>
              }
            </button>
            <button
              class="btn-icon"
              type="button"
              aria-label="Conversation options"
              title="Conversation options"
              [attr.aria-expanded]="menuOpen()"
              (click)="menuOpen.set(!menuOpen())"
            >
              <svg lucideMoreHorizontal [size]="19"></svg>
            </button>
            @if (menuOpen()) {
              <div class="card chat-topbar__menu">
                <button class="btn-secondary" type="button" (click)="newChat()">New chat</button>
              </div>
            }
          </div>
        </header>

        <div class="chat-content" [class.chat-content--empty]="messages().length === 0">
          @if (messages().length === 0) {
            <div class="chat-empty">
              <div class="chat-empty__mark" aria-hidden="true">
                <svg lucideSparkles [size]="27" [strokeWidth]="1.65"></svg>
              </div>
              <h2>What should I work on?</h2>
              <p>Research a topic, work with a file, or ask Nova to help with a task.</p>
            </div>
          } @else {
            <div class="chat-log" role="log" aria-label="Messages">
              @for (m of messages(); track $index) {
                <div class="chat-message" [class]="'chat-message--' + m.role">
                  <div class="chat-message__avatar" aria-hidden="true">
                    @if (m.role === 'agent') {
                      <app-agent-icon [size]="20" />
                    } @else {
                      LU
                    }
                  </div>
                  <div class="chat-message__body">
                    <div class="chat-message__name">{{ m.role === 'agent' ? 'Nova' : 'You' }}</div>
                    <div class="chat-message__bubble" [class.chat-message__bubble--error]="m.ok === false">{{ m.text }}</div>
                  </div>
                </div>
              }
              @if (loading()) {
                <div class="chat-message chat-message--agent">
                  <div class="chat-message__avatar" aria-hidden="true"><app-agent-icon [size]="20" /></div>
                  <div class="chat-message__body">
                    <div class="chat-message__name">Nova</div>
                    <div class="chat-message__bubble chat-message__bubble--thinking">Thinking…</div>
                  </div>
                </div>
              }
              <div #logEnd></div>
            </div>
          }

          <div class="chat-input-bar">
            <input
              #messageInput
              [value]="input()"
              (input)="input.set($any($event.target).value)"
              (keydown)="onKeyDown($event)"
              aria-label="Message Nova"
              placeholder="Message Nova…"
              [disabled]="loading()"
            />
            <input
              #fileInput
              type="file"
              hidden
              accept=".txt,.md,.pdf,.docx"
              (change)="onFile($event)"
            />
            <div class="chat-input-bar__actions">
              <button
                class="btn-icon"
                type="button"
                title="Attach a document"
                aria-label="Attach a document"
                (click)="fileInput.click()"
                [disabled]="loading()"
              >
                <svg lucidePaperclip [size]="17"></svg>
              </button>
              <button
                class="send"
                type="button"
                title="Send message"
                aria-label="Send message"
                (click)="send()"
                [disabled]="loading() || !input().trim()"
              >
                <svg lucideArrowUp [size]="20"></svg>
              </button>
            </div>
          </div>

          @if (messages().length === 0) {
            <div class="chat-prompts" role="group" aria-label="Suggested prompts">
              <button type="button" (click)="input.set('Research the latest information about '); messageInput.focus()">
                <svg lucideGlobe [size]="15"></svg> Research a topic
              </button>
              <button type="button" (click)="input.set('Summarize this document: '); messageInput.focus()">
                <svg lucideFileText [size]="15"></svg> Summarize a file
              </button>
              <button type="button" (click)="input.set('Make a step-by-step plan for '); messageInput.focus()">
                <svg lucideListChecks [size]="15"></svg> Plan a task
              </button>
            </div>
          }
        </div>
      </section>

      <aside class="today-companion" aria-label="Agent overview">
        <app-companion-panel [status]="agentStatus()" />
        <div class="mascot-stage">
          <img
            class="mascot"
            [src]="loading() ? '/assets/agent-working.png' : '/assets/agent-idle.png'"
            [alt]="loading() ? 'Agent working on your request' : 'Agent waiting'"
            width="520"
            height="520"
          />
        </div>
      </aside>
    </div>
  `,
})
export class HomePage {
  private readonly agent = inject(AgentService);
  private readonly logEnd = viewChild<ElementRef<HTMLElement>>('logEnd');

  protected readonly messages = signal<Message[]>([]);
  protected readonly input = signal('');
  protected readonly loading = signal(false);
  protected readonly bookmarked = signal(false);
  protected readonly menuOpen = signal(false);

  protected readonly title = computed(() => {
    const first = this.messages()[0];
    if (!first) return 'Today';
    return first.text.length > 48 ? `${first.text.slice(0, 48)}…` : first.text;
  });

  protected readonly agentStatus = computed<AgentStatus>(() =>
    this.loading() ? 'thinking' : this.messages().some((m) => m.ok === false) ? 'error' : 'ready',
  );

  constructor() {
    effect(() => {
      this.messages();
      this.loading();
      // wait for the DOM to render the new message before scrolling
      queueMicrotask(() => this.logEnd()?.nativeElement.scrollIntoView({ behavior: 'smooth' }));
    });
  }

  private push(m: Message) {
    this.messages.update((prev) => [...prev, m]);
  }

  protected newChat() {
    this.messages.set([]);
    this.menuOpen.set(false);
  }

  protected onKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      this.send();
    }
  }

  protected async send() {
    const task = this.input().trim();
    if (!task || this.loading()) return;
    this.input.set('');
    this.push({ role: 'user', text: task });
    this.loading.set(true);
    try {
      const data = await this.agent.runTask(task);
      this.push({ role: 'agent', text: data.result, ok: true });
    } catch (err) {
      this.push({ role: 'agent', text: `Error: ${errorMessage(err)}`, ok: false });
    } finally {
      this.loading.set(false);
    }
  }

  protected async onFile(e: Event) {
    const el = e.target as HTMLInputElement;
    const file = el.files?.[0];
    el.value = '';
    if (!file) return;
    this.push({ role: 'user', text: `Uploaded document: ${file.name}` });
    try {
      const data = await this.agent.uploadDocument(file);
      this.push({
        role: 'agent',
        text: `Got it — I stored "${data.filename}" (${data.characters_extracted} characters) in my memory. I can use it as context from now on.`,
        ok: true,
      });
    } catch (err) {
      this.push({ role: 'agent', text: `Couldn't store that file: ${errorMessage(err)}`, ok: false });
    }
  }
}
