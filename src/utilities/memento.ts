import type {NavigationMemento} from "../constants/types";
import {goto} from "$app/navigation";
import {containers, gallery, resetFilter, tags} from "../stores/general.svelte";

// Singleton representing navigation history within application.
// Replaces native history mechanism.
class NavigationHistory {
    private history: NavigationMemento[] = []
    private currentIndex: number = -1
    public isRestoring: boolean = false

    get current(): NavigationMemento {
        return this.history[this.currentIndex]
    }

    push(memento: NavigationMemento) {
        if (this.isRestoring) return
        if (this.currentIndex >= 0 && this.isEqual(this.current, memento)) return

        this.history = this.history.slice(0, this.currentIndex + 1);
        this.history.push({...memento});
        this.currentIndex++;
    }

    async pop() {
        if (this.isRestoring) return
        await this.undo()
        this.history.pop()
    }

    async undo() {
        if (this.currentIndex > 0) {
            this.currentIndex--;
            await this.restore(this.current);
        }
    }

    async redo() {
        if (this.currentIndex < this.history.length - 1) {
            this.currentIndex++;
            await this.restore(this.current);
        }
    }

    private async restore(memento: NavigationMemento) {
        this.isRestoring = true;

        if (memento.navigationWindowType === "gallery") {
            if (memento.filterContent !== undefined)
                gallery.filterContent = memento.filterContent;

            if (memento.fileFilter !== undefined)
                gallery.fileFilter = JSON.parse(JSON.stringify(memento.fileFilter));
            else resetFilter();

            if (memento.sortOption !== undefined)
                gallery.sortOption = memento.sortOption;

            if (memento.firstItemIndex !== undefined)
                gallery.pageNum = Math.max(1, Math.floor(memento.firstItemIndex / gallery.pageSize) + 1);

        } else if (memento.navigationWindowType === "tags") {
            if (memento.firstItemIndex !== undefined)
                tags.pageNum = Math.max(1, Math.floor(memento.firstItemIndex / tags.pageSize) + 1);

        } else if (memento.navigationWindowType === "containers") {
            if (memento.firstItemIndex !== undefined)
                containers.pageNum = Math.max(1, Math.floor(memento.firstItemIndex / containers.pageSize) + 1);
        }

        if (window.location.pathname !== memento.navigationUrl) {
            await goto(memento.navigationUrl, {replaceState: true});
        }

        setTimeout(() => {
            this.isRestoring = false;
        }, 50);
    }

    private isEqual(a: NavigationMemento, b: NavigationMemento): boolean {
        return a.navigationUrl === b.navigationUrl &&
            a.navigationWindowType === b.navigationWindowType &&
            a.firstItemIndex === b.firstItemIndex &&
            a.filterContent === b.filterContent &&
            a.activeSearch === b.activeSearch &&
            a.sortOption === b.sortOption &&
            JSON.stringify(a.fileFilter) === JSON.stringify(b.fileFilter);
    }

    /**
     * Replaces native navigation history mechanism with custom implementation.
     */
    setupListeners() {
        window.addEventListener('mouseup', (e) => {
            if (e.button === 3) {
                e.preventDefault();
                this.undo();
            }
            if (e.button === 4) {
                e.preventDefault();
                this.redo();
            }
        });
        window.addEventListener('keydown', (e) => {
            if (e.altKey && e.key === 'ArrowLeft') {
                e.preventDefault();
                this.undo();
            }
            if (e.altKey && e.key === 'ArrowRight') {
                e.preventDefault();
                this.redo();
            }
        });
    }
}

export const navigationHistory = new NavigationHistory();

if (typeof window !== 'undefined') {
    navigationHistory.setupListeners();
}
