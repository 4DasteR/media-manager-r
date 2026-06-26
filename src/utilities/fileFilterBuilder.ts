import type {FileFilter, FilterDate, FilterDuration, FilterResolution,} from "../constants/types";
import {FILTER_PREFIXES} from "../constants/gallery";
import {
    parseAspectFilter,
    parseDateFilter,
    parseDurationFilter,
    parseHeightFilter,
    parseResFilter,
    parseWidthFilter
} from "./util";

export class FileFilterBuilder {
    private filter: FileFilter;

    constructor(initial?: Partial<FileFilter>) {
        this.filter = {
            image: initial?.image ?? true,
            video: initial?.video ?? true,
            audio: initial?.audio ?? true,
            only_favorites: initial?.only_favorites ?? false,
        };

        if (initial?.names) this.filter.names = [...initial.names];
        if (initial?.tags) this.filter.tags = [...initial.tags];
        if (initial?.exclude_tags) this.filter.exclude_tags = [...initial.exclude_tags]
        if (initial?.extensions) this.filter.extensions = [...initial.extensions];
        if (initial?.durations) this.filter.durations = [...initial.durations];
        if (initial?.dates) this.filter.dates = [...initial.dates];
        if (initial?.resolutions) this.filter.resolutions = [...initial.resolutions];
    }

    withImage(value: boolean): this {
        this.filter.image = value;
        return this;
    }

    withVideo(value: boolean): this {
        this.filter.video = value;
        return this;
    }

    withAudio(value: boolean): this {
        this.filter.audio = value;
        return this;
    }

    toggleType(type: "image" | "video" | "audio"): this {
        const current = this.filter[type];

        if (!current) {
            this.filter[type] = true;
            return this;
        }

        const activeCount = [
            this.filter.image,
            this.filter.video,
            this.filter.audio,
        ].filter(Boolean).length;

        if (activeCount > 1) {
            this.filter[type] = false;
        }

        return this;
    }

    withFavorites(value: boolean): this {
        this.filter.only_favorites = value;
        return this;
    }

    toggleFavorites(): this {
        this.filter.only_favorites = !this.filter.only_favorites;
        return this;
    }

    withNames(names: string[]): this {
        if (names.length > 0) {
            this.filter.names = [...names];
        } else {
            delete this.filter.names;
        }
        return this;
    }

    withTags(tags: string[]): this {
        if (tags.length > 0) {
            this.filter.tags = [...tags];
        } else {
            delete this.filter.tags;
        }
        return this;
    }

    withExcludeTags(excludeTags: string[]): this {
        if (excludeTags.length > 0) {
            this.filter.exclude_tags = [...excludeTags]
        } else {
            delete this.filter.exclude_tags
        }
        return this
    }

    withContainers(containers: string[]): this {
        if (containers.length > 0) {
            this.filter.containers = [...containers];
        } else {
            delete this.filter.containers;
        }
        return this;
    }

    withExtensions(extensions: string[]): this {
        if (extensions.length > 0) {
            this.filter.extensions = [...extensions];
        } else {
            delete this.filter.extensions;
        }
        return this;
    }

    withDurations(durations: FilterDuration[]): this {
        if (durations.length > 0) {
            this.filter.durations = [...durations];
            this.filter.image = false;
            if (!this.filter.video && !this.filter.audio) {
                this.filter.video = true;
                this.filter.audio = true;
            }
        } else {
            delete this.filter.durations;
        }
        return this;
    }

    withDates(dates: FilterDate[]): this {
        if (dates.length > 0) {
            this.filter.dates = [...dates];
        } else {
            delete this.filter.dates;
        }
        return this;
    }

    withResolutions(resolutions: FilterResolution[]): this {
        if (resolutions.length > 0) {
            this.filter.resolutions = [...resolutions];
            this.filter.audio = false;
            if (!this.filter.image && !this.filter.video) {
                this.filter.image = true;
                this.filter.video = true;
            }
        } else {
            delete this.filter.resolutions;
        }
        return this;
    }

    fromString(filterString: string): this {
        delete this.filter.names;
        delete this.filter.tags;
        delete this.filter.exclude_tags
        delete this.filter.containers;
        delete this.filter.extensions;
        delete this.filter.durations;
        delete this.filter.dates;
        delete this.filter.resolutions;

        if (!filterString?.trim()) return this;

        const names: string[] = [];
        const tags: string[] = [];
        const excludeTags: string[] = []
        const containers: string[] = [];
        const extensions: string[] = [];
        const durations: FilterDuration[] = [];
        const dates: FilterDate[] = [];
        const resolutions: FilterResolution[] = [];

        const excludeTagPrefix = `-${FILTER_PREFIXES.tag}` as const

        for (const part of filterString.split(";")) {
            const segment = part.trim();
            if (!segment) continue;

            if (segment.startsWith(FILTER_PREFIXES.tag)) {
                const value = segment.slice(FILTER_PREFIXES.tag.length).trim();
                if (value) tags.push(value);
            } else if (segment.startsWith(excludeTagPrefix)) {
                const value = segment.slice(excludeTagPrefix.length).trim()
                if (value) excludeTags.push(value)
            } else if (segment.startsWith(FILTER_PREFIXES.ext)) {
                const value = segment.slice(FILTER_PREFIXES.ext.length).trim();
                if (value) extensions.push(value);
            } else if (segment.startsWith(FILTER_PREFIXES.dur)) {
                const value = segment.slice(FILTER_PREFIXES.dur.length).trim();
                const duration = parseDurationFilter(value);
                if (duration) durations.push(duration);
            } else if (segment.startsWith(FILTER_PREFIXES.container)) {
                const value = segment.slice(FILTER_PREFIXES.container.length).trim();
                if (value) containers.push(value);
            } else if (segment.startsWith(FILTER_PREFIXES.date)) {
                const value = segment.slice(FILTER_PREFIXES.date.length).trim();
                const date = parseDateFilter(value);
                if (date) dates.push(date);
            } else if (segment.startsWith(FILTER_PREFIXES.res)) {
                const value = segment.slice(FILTER_PREFIXES.res.length).trim();
                const res = parseResFilter(value);
                if (res) resolutions.push(res);
            } else if (segment.startsWith(FILTER_PREFIXES.w)) {
                const value = segment.slice(FILTER_PREFIXES.w.length).trim();
                const wRes = parseWidthFilter(value);
                if (wRes) resolutions.push(wRes);
            } else if (segment.startsWith(FILTER_PREFIXES.h)) {
                const value = segment.slice(FILTER_PREFIXES.h.length).trim();
                const hRes = parseHeightFilter(value);
                if (hRes) resolutions.push(hRes);
            } else if (segment.startsWith(FILTER_PREFIXES.asp)) {
                const value = segment.slice(FILTER_PREFIXES.asp.length).trim();
                const aspRes = parseAspectFilter(value);
                if (aspRes) resolutions.push(aspRes);
            } else {
                names.push(segment.replace(/\\/g, "/"));
            }
        }

        return this.withNames(names)
            .withTags(tags)
            .withExcludeTags(excludeTags)
            .withContainers(containers)
            .withExtensions(extensions)
            .withDurations(durations)
            .withDates(dates)
            .withResolutions(resolutions)
    }

    reset(): this {
        this.filter = {
            image: true,
            video: true,
            audio: true,
            only_favorites: false,
        };
        return this;
    }

    build(): FileFilter {
        const result: FileFilter = {
            image: this.filter.image,
            video: this.filter.video,
            audio: this.filter.audio,
            only_favorites: this.filter.only_favorites,
        };

        if (this.filter.names) result.names = [...this.filter.names];
        if (this.filter.tags) result.tags = [...this.filter.tags];
        if (this.filter.exclude_tags) result.exclude_tags = [...this.filter.exclude_tags]
        if (this.filter.containers) result.containers = [...this.filter.containers];
        if (this.filter.extensions) result.extensions = [...this.filter.extensions];
        if (this.filter.durations) result.durations = [...this.filter.durations];
        if (this.filter.dates) result.dates = [...this.filter.dates];
        if (this.filter.resolutions) result.resolutions = [...this.filter.resolutions];

        return result;
    }

    isValid(): boolean {
        return this.filter.image || this.filter.video || this.filter.audio;
    }

    hasContentFilter(): boolean {
        return !!(
            this.filter.names?.length ||
            this.filter.tags?.length ||
            this.filter.exclude_tags?.length ||
            this.filter.containers?.length ||
            this.filter.extensions?.length ||
            this.filter.durations?.length ||
            this.filter.dates?.length ||
            this.filter.resolutions?.length ||
            this.filter.only_favorites
        );
    }
}

export const createFileFilterBuilder = (initial?: Partial<FileFilter>) => {
    return new FileFilterBuilder(initial);
};
