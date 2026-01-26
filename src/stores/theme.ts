import {derived, type Readable, type Writable, writable} from 'svelte/store'
import type {Theme} from '../structures/types'

// Type definitions
type ColorScheme = {
    primary: string,
    primaryGradient: string,
    secondary: string
    background: string
    text: string
    accent: string
    sidebar: string
}

type ColorSchemes = Record<Theme, ColorScheme>

// Color schemes definition
const colorSchemes: ColorSchemes = {
    light: {
        primary: '#3498db',
        primaryGradient: '#400b9a',
        secondary: '#2ecc71',
        background: '#ffffff',
        text: '#333333',
        accent: '#e74c3c',
        sidebar: "#fff"
    },
    warm: {
        primary: '#e67e22',
        primaryGradient: '#882305',
        secondary: '#d35400',
        background: '#fef9e7',
        text: '#34495e',
        accent: '#e74c3c',
        sidebar: "#fff"
    },
    dark: {
        primary: '#400b9a',
        primaryGradient: '#020c8a',
        secondary: '#9575cd',
        background: '#16162a',
        text: '#e8e8e8',
        accent: '#ff7675',
        sidebar: "#fff"
    }
}

// Current theme name store
export const theme: Writable<Theme> = writable('light')

// Derived store that gives you the actual colors
export const colors: Readable<ColorScheme> = derived(theme, ($theme): ColorScheme => {
    return colorSchemes[$theme] || colorSchemes.light
})

// Type guard to check if a string is a valid theme name
function isValidTheme(themeName: string): themeName is Theme {
    return themeName in colorSchemes
}

// Get available theme names
export function getAvailableThemes(): Theme[] {
    return Object.keys(colorSchemes) as Theme[]
}

// Get a specific color scheme
export function getColorScheme(themeName: Theme): ColorScheme {
    return colorSchemes[themeName]
}

// Apply theme to DOM
export function applyTheme(themeName: string): void {
    if (!isValidTheme(themeName)) {
        console.warn(`Theme "${themeName}" not found, falling back to light`)
        themeName = 'light'
    }

    theme.set(themeName as Theme)

    const schemeColors = colorSchemes[themeName as Theme]
    const root = document.documentElement

    Object.entries(schemeColors).forEach(([colorName, colorValue]) => {
        root.style.setProperty(`--color-${colorName}`, colorValue)
    })

    localStorage.setItem('app-theme', themeName)
}

// Initialize theme from localStorage or settings
export function initTheme(settingsTheme: Theme | null = null): Theme {
    const savedTheme = settingsTheme || localStorage.getItem('app-theme') || 'light'

    const validTheme: Theme = isValidTheme(savedTheme) ? savedTheme : 'light'

    applyTheme(validTheme)
    return validTheme
}

// Get current theme synchronously
export function getCurrentTheme(): Theme {
    let currentTheme: Theme = 'light'
    const unsubscribe = theme.subscribe(value => {
        currentTheme = value
    })
    unsubscribe()
    return currentTheme
}

// Get current colors synchronously
export function getCurrentColors(): ColorScheme {
    return colorSchemes[getCurrentTheme()]
}

// Toggle between light and dark
export function toggleTheme(): Theme {
    const current = getCurrentTheme()
    const newTheme: Theme = current === 'light' ? 'dark' : 'light'
    applyTheme(newTheme)
    return newTheme
}

// Export types
export type { ColorScheme, ColorSchemes }