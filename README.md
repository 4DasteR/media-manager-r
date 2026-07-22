# Media Manager R
Media Manager R is a multiplatform desktop application designed for efficient management of multimedia files. With vast amount of multimedia files, finding specific one can be hard, especially if you are looking for something very specific. This application solves that issue. Similarly to booru style pages it allows for tagging and additionally grouping multimedia files for more efficient search and maintainance. 

## Used Technologies
- Tauri (Rust + SvelteKit)

- Frontend: 
  - SvelteKit
  - TypeScript
  - SCSS
- Backend (core):
  - Rust
  - SQLite
  - Rayon
  - JWalk
  - Fast Image Resize
  - Notify

> **Note:** <br>
> Full list of backend dependencies is available in [cargo.toml](./src-tauri/Cargo.toml) file.

## Features
- Automatic database-filesystem synchronization mechanism, with disks' changes detection and correction
- Paginated multimedia files browsing with thumbnails for quick preview
- Automatic thumbnail generation for multimedia files
- Dynamically sized pages depending on window resolution
- Custom history tracking via memento design pattern to treat change in filter or sorting algorithm as new state.
- Sorting multimedia files based on: pathname, size (ASC and DESC), and modification date (ASC and DESC)
- Attaching or removing tags from multimedia files
- Grouping multimedia files into containers
- Extensive filtering logic for multimedia files (multiple options can be combined):
  - by pathname (using SQLite FTS5)
  - only favorited files
  - by types: image, video, audio (any combination of those)
  - by tag
  - by file extension
  - by container to which the file belongs to
  - by duration (defaults to videos and audios):
    - exact duration
    - range of durations
    - greater than
    - greater than or equal
    - less than
    - less than or equal
  - by modified date:
    - exact date (`YYYY-MM-DD`)
    - year (`YYYY`)
    - month (`YYYY-MM`)
    - years range (`YYYY..YYYY`)
    - date range (`YYYY-MM-DD..YYYY-MM-DD`)
    - before date (`YYYY-MM-DD`)
    - after date (`YYYY-MM-DD`)
  - by resolution (defaults to images and videos):
    - exact (`[w]x[h]` or standard name)
    - exact with tolerance (`~[exact]` or `[exact]~[tolerance percentage]`)
    - width
    - height
    - width with tolerance (`~[width]` or `[width]~[tolerance percentage]`)
    - height with tolerance (`~[height]` or `[height]~[tolerance percentage]`)
    - width greater than
    - width greater than or equal
    - width less than
    - width less than or equal
    - height greater than
    - height greater than or equal
    - height less than
    - height less than or equal
    - aspect ratio

> **Note:** <br>
> While filter is defined as a chain of text elements there is a convenient visual builder that creates filter string for you.
  

## AI Usage
- Proper introduction of FTS5 into database.
- Frontend optimization.
- Parsing functions in [util.ts](./src/utilities/util.ts)
- Gallery search bar and filter builder window chip elements.
- Generating new FileFilter enums *to_sql* implementations, due to their repetetive implementation logic.
- Generating of seeding tags now and in the future.

## Attributions
- Designing, development, programming: [4DasteR](https://github.com/4DasteR)
- Application icon design: [kookikuri](https://www.instagram.com/kookikuri/)
- Other SVG icons: [svgrepo.com](https://www.svgrepo.com/)
