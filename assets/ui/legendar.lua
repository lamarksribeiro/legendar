-- Legendar's interface: everything on screen that is not the video or the subtitles.
-- Drawn with ASS over mpv; talks to the Rust side with script messages (see docs/architecture.md).
local mp = require 'mp'
local utils = require 'mp.utils'
local options = require 'mp.options'

local opt = { ui = 'en' }
options.read_options(opt, 'legendar')

-- ── Words ───────────────────────────────────────────────────────────────────────────────────────────────────────────

local WORDS = {
    en = {
        drop = 'Drop a video here', hint = 'or start with one of these', open = 'Open file', paste = 'Paste link',
        subtitles = 'Subtitles', subtitles_in = 'Subtitles in', off = 'Off', translate = 'Translate to', spoken = 'Spoken language',
        auto = 'Detect automatically', detected = 'detected', save = 'Save as .srt', from_file = 'From the file',
        audio = 'Audio', no_audio = 'No audio tracks', track = 'Track', settings = 'Settings', speed = 'Speed', size = 'Subtitle size',
        delay = 'Subtitle delay', position = 'Subtitle height', sync = 'Audio delay', volume = 'Volume', muted = 'Muted',
        detect = 'Listening for the language', work = 'Writing subtitles', download = 'Downloading language model',
        play_now = 'Space to play now', silent = 'No speech found', original = 'No translation from %s yet: showing the original',
        saved = 'Saved to %s', no_link = 'There is no link in the clipboard', failed = 'Subtitles failed: %s',
        opening = 'Opening the link', cannot_open_link = 'Could not open this link. Video pages need an up-to-date yt-dlp',
        cannot_open = 'Could not open this video', shot = 'Screenshot saved', none = 'No subtitles to save yet', normal = 'Normal',
        accuracy = 'Accuracy', automatic = 'Automatic', high = 'High', fast = 'Fast',
    },
    pt = {
        drop = 'Solte um vídeo aqui', hint = 'ou comece por um destes', open = 'Abrir arquivo', paste = 'Colar link',
        subtitles = 'Legendas', subtitles_in = 'Legendas em', off = 'Desligadas', translate = 'Traduzir para', spoken = 'Idioma falado',
        auto = 'Detectar automaticamente', detected = 'detectado', save = 'Salvar em .srt', from_file = 'Do arquivo',
        audio = 'Áudio', no_audio = 'Sem faixas de áudio', track = 'Faixa', settings = 'Ajustes', speed = 'Velocidade', size = 'Tamanho da legenda',
        delay = 'Atraso da legenda', position = 'Altura da legenda', sync = 'Atraso do áudio', volume = 'Volume', muted = 'Sem som',
        detect = 'Identificando o idioma', work = 'Escrevendo as legendas', download = 'Baixando modelo do idioma',
        play_now = 'Espaço para assistir já', silent = 'Nenhuma fala encontrada', original = 'Ainda não há tradução de %s: mostrando o original',
        saved = 'Salvo em %s', no_link = 'Não há um link na área de transferência', failed = 'Falha nas legendas: %s',
        opening = 'Abrindo o link', cannot_open_link = 'Não foi possível abrir este link. Páginas de vídeo precisam do yt-dlp atualizado',
        cannot_open = 'Não foi possível abrir este vídeo', shot = 'Imagem salva', none = 'Ainda não há legendas para salvar', normal = 'Normal',
        accuracy = 'Precisão', automatic = 'Automática', high = 'Alta', fast = 'Rápida',
    },
    es = {
        drop = 'Suelta un video aquí', hint = 'o empieza con uno de estos', open = 'Abrir archivo', paste = 'Pegar enlace',
        subtitles = 'Subtítulos', subtitles_in = 'Subtítulos en', off = 'Desactivados', translate = 'Traducir a', spoken = 'Idioma hablado',
        auto = 'Detectar automáticamente', detected = 'detectado', save = 'Guardar en .srt', from_file = 'Del archivo',
        audio = 'Audio', no_audio = 'Sin pistas de audio', track = 'Pista', settings = 'Ajustes', speed = 'Velocidad', size = 'Tamaño de subtítulos',
        delay = 'Retraso de subtítulos', position = 'Altura de subtítulos', sync = 'Retraso del audio', volume = 'Volumen', muted = 'Silencio',
        detect = 'Identificando el idioma', work = 'Escribiendo los subtítulos', download = 'Descargando modelo del idioma',
        play_now = 'Espacio para ver ya', silent = 'No se encontró voz', original = 'Aún no hay traducción de %s: se muestra el original',
        saved = 'Guardado en %s', no_link = 'No hay un enlace en el portapapeles', failed = 'Fallaron los subtítulos: %s',
        opening = 'Abriendo el enlace', cannot_open_link = 'No se pudo abrir este enlace. Las páginas de video necesitan yt-dlp actualizado',
        cannot_open = 'No se pudo abrir este video', shot = 'Captura guardada', none = 'Aún no hay subtítulos que guardar', normal = 'Normal',
        accuracy = 'Precisión', automatic = 'Automática', high = 'Alta', fast = 'Rápida',
    },
}
local T = WORDS[opt.ui] or WORDS.en

-- ── Look ────────────────────────────────────────────────────────────────────────────────────────────────────────────

local INK, DIM, ACCENT, PANEL, LINE = 'F4F4F5', 'A1A1AA', 'F5B83D', '17171A', '3F3F46'
local FONT = mp.get_property('platform') == 'windows' and 'Segoe UI' or 'sans-serif'
local BAR = 92 -- height of the controls
local HIDE = 2.2 -- seconds without moving the mouse

-- 24x24, filled; a hole is a shape drawn the other way round
local function rrect(x0, y0, x1, y1, r, hole)
    r = math.min(r, (x1 - x0) / 2, (y1 - y0) / 2)
    local c = r * 0.448 -- distance from the corner to the control points
    if hole then
        return string.format(
            'm %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f',
            x0 + r, y0, x0 + r, y0, x0 + c, y0, x0, y0 + c, x0, y0 + r, x0, y1 - r, x0, y1 - c, x0 + c, y1, x0 + r, y1, x1 - r, y1,
            x1 - c, y1, x1, y1 - c, x1, y1 - r, x1, y0 + r, x1, y0 + c, x1 - c, y0, x1 - r, y0)
    end
    return string.format(
        'm %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f l %f %f b %f %f %f %f %f %f',
        x0 + r, y0, x1 - r, y0, x1 - c, y0, x1, y0 + c, x1, y0 + r, x1, y1 - r, x1, y1 - c, x1 - c, y1, x1 - r, y1, x0 + r, y1,
        x0 + c, y1, x0, y1 - c, x0, y1 - r, x0, y0 + r, x0, y0 + c, x0 + c, y0, x0 + r, y0)
end

local SPEAKER = 'm 3 9 l 7 9 l 12 4.5 l 12 19.5 l 7 15 l 3 15 '
local ICON = {
    play = 'm 7 4 l 20 12 l 7 20',
    pause = rrect(6, 4, 10, 20, 1) .. ' ' .. rrect(14, 4, 18, 20, 1),
    back = 'm 11 5.5 l 3 12 l 11 18.5 m 20.5 5.5 l 12.5 12 l 20.5 18.5',
    forward = 'm 13 5.5 l 21 12 l 13 18.5 m 3.5 5.5 l 11.5 12 l 3.5 18.5',
    volume = SPEAKER .. 'm 14.6 8.9 b 16.4 10.6 16.4 13.4 14.6 15.1 l 15.8 16.3 b 18.3 13.9 18.3 10.1 15.8 7.7 '
        .. 'm 17.6 6 b 21 9.3 21 14.7 17.6 18 l 18.8 19.2 b 22.9 15.2 22.9 8.8 18.8 4.8',
    quiet = SPEAKER .. 'm 14.6 8.9 b 16.4 10.6 16.4 13.4 14.6 15.1 l 15.8 16.3 b 18.3 13.9 18.3 10.1 15.8 7.7',
    mute = SPEAKER .. 'm 15.2 9.6 l 16.4 8.4 l 18.6 10.6 l 20.8 8.4 l 22 9.6 l 19.8 11.8 l 22 14 l 20.8 15.2 l 18.6 13 l 16.4 15.2 l 15.2 14 l 17.4 11.8',
    subtitles = rrect(2, 4.5, 22, 19.5, 3.5) .. ' ' .. rrect(3.7, 6.2, 20.3, 17.8, 2, true) .. ' '
        .. rrect(6, 10, 10, 11.7, 0.8) .. ' ' .. rrect(11.5, 10, 18, 11.7, 0.8) .. ' ' .. rrect(6, 13.6, 14.5, 15.3, 0.8),
    audio = rrect(3, 9.5, 4.8, 14.5, 0.9) .. ' ' .. rrect(7.1, 6, 8.9, 18, 0.9) .. ' ' .. rrect(11.1, 3.5, 12.9, 20.5, 0.9) .. ' '
        .. rrect(15.1, 7, 16.9, 17, 0.9) .. ' ' .. rrect(19.2, 10, 21, 14, 0.9),
    settings = rrect(3, 7.1, 21, 8.7, 0.8) .. ' ' .. rrect(3, 15.3, 21, 16.9, 0.8) .. ' ' .. rrect(13, 4.9, 19, 10.9, 3) .. ' '
        .. rrect(5, 13.1, 11, 19.1, 3),
    fullscreen = 'm 4 4 l 10 4 l 10 5.8 l 5.8 5.8 l 5.8 10 l 4 10 m 14 4 l 20 4 l 20 10 l 18.2 10 l 18.2 5.8 l 14 5.8 '
        .. 'm 4 14 l 5.8 14 l 5.8 18.2 l 10 18.2 l 10 20 l 4 20 m 18.2 14 l 20 14 l 20 20 l 14 20 l 14 18.2 l 18.2 18.2',
    window = 'm 8.2 4 l 10 4 l 10 10 l 4 10 l 4 8.2 l 8.2 8.2 m 14 4 l 15.8 4 l 15.8 8.2 l 20 8.2 l 20 10 l 14 10 '
        .. 'm 4 14 l 10 14 l 10 20 l 8.2 20 l 8.2 15.8 l 4 15.8 m 14 14 l 20 14 l 20 15.8 l 15.8 15.8 l 15.8 20 l 14 20',
    check = 'm 4.5 12.6 l 6 11.1 l 10 15.1 l 18 7.1 l 19.5 8.6 l 10 18.1',
    more = 'm 9 6 l 15 12 l 9 18 l 7.8 16.8 l 12.6 12 l 7.8 7.2',
    less = 'm 15 6 l 9 12 l 15 18 l 16.2 16.8 l 11.4 12 l 16.2 7.2',
    minus = rrect(5, 11, 19, 13, 1),
    plus = rrect(5, 11, 19, 13, 1) .. ' ' .. rrect(11, 5, 13, 19, 1),
}

-- ── State ───────────────────────────────────────────────────────────────────────────────────────────────────────────

local engine = { phase = 'idle' }
local targets, spoken = {}, {}
local prop = {}
local W, H, S = 1280, 720, 1
local mouse = { x = -1, y = -1, inside = false, moved = 0 }
local alpha = 0
local zones, held = {}, nil
local menu, toast = nil, nil
local raised = false
local opening = false -- a link, until it plays or fails

local overlay = mp.create_osd_overlay('ass-events')
overlay.z = 10
local ruler = mp.create_osd_overlay('ass-events')
ruler.compute_bounds, ruler.hidden = true, true

local request -- draws soon

local function say(...) mp.commandv('script-message', 'legendar', ...) end

local function announce(text, seconds, bar)
    toast = { text = text, bar = bar, till = mp.get_time() + (seconds or 1.2) }
    request()
end

-- ── Drawing ─────────────────────────────────────────────────────────────────────────────────────────────────────────

local out = {}

local function colour(c, a)
    return string.format('\\1c&H%s%s%s&\\1a&H%02X&', c:sub(5, 6), c:sub(3, 4), c:sub(1, 2), math.floor(255 * (1 - math.max(0, math.min(1, a))) + 0.5))
end

local function shape(path, c, a, x, y, k)
    out[#out + 1] = string.format('{\\an7\\pos(%f,%f)\\bord0\\shad0\\fscx%f\\fscy%f%s\\p1}%s{\\p0}', x or 0, y or 0, (k or 1) * 100, (k or 1) * 100, colour(c, a), path)
end

local function box(x0, y0, x1, y1, r, c, a)
    if x1 > x0 and y1 > y0 then shape(rrect(0, 0, x1 - x0, y1 - y0, r), c, a, x0, y0) end
end

local function icon(name, cx, cy, size, c, a)
    local k = size / 24
    -- an invisible frame keeps every icon in the same 24x24 box
    shape('m 0 0 m 24 24 ' .. ICON[name], c, a, cx - size / 2, cy - size / 2, k)
end

local function escape(s)
    return (tostring(s):gsub('\\', '\\\239\187\191'):gsub('{', '\\{'):gsub('\n', ' '))
end

local function text(s, x, y, align, size, c, a, bold, clip)
    out[#out + 1] = string.format('{\\an%d\\pos(%f,%f)\\fn%s\\fs%f\\b%d\\bord0\\shad0\\q2%s%s}%s', align, x, y, FONT, size, bold and 1 or 0, colour(c, a),
        clip and string.format('\\clip(%f,%f,%f,%f)', clip[1], clip[2], clip[3], clip[4]) or '', escape(s))
end

local widths = {}
local function width(s, size, bold)
    local key = size .. (bold and 'b' or '') .. s
    if not widths[key] then
        ruler.res_x, ruler.res_y = 4000, 1000
        ruler.data = string.format('{\\an7\\pos(0,0)\\fn%s\\fs%f\\b%d\\bord0\\shad0\\q2}%s', FONT, size, bold and 1 or 0, escape(s))
        local r = ruler:update()
        widths[key] = r and r.x1 and math.max(0, r.x1 - r.x0) or #s * size * 0.5
    end
    return widths[key]
end

local function shorten(s, size, max, bold)
    if width(s, size, bold) <= max then return s end
    local chars = {}
    for c in s:gmatch('[%z\1-\127\194-\244][\128-\191]*') do chars[#chars + 1] = c end
    local lo, hi = 0, #chars
    while lo < hi do
        local mid = math.ceil((lo + hi) / 2)
        if width(table.concat(chars, '', 1, mid) .. '…', size, bold) <= max then lo = mid else hi = mid - 1 end
    end
    return table.concat(chars, '', 1, lo) .. '…'
end

local function zone(x0, y0, x1, y1, z)
    z.x0, z.y0, z.x1, z.y1 = x0, y0, x1, y1
    zones[#zones + 1] = z
    return mouse.inside and mouse.x >= x0 and mouse.x < x1 and mouse.y >= y0 and mouse.y < y1
end

local function clock(t)
    t = math.max(0, math.floor(t or 0))
    local h, m, s = math.floor(t / 3600), math.floor(t / 60) % 60, t % 60
    return h > 0 and string.format('%d:%02d:%02d', h, m, s) or string.format('%d:%02d', m, s)
end

-- ── Menus ───────────────────────────────────────────────────────────────────────────────────────────────────────────

local open_menu, close_menu

local function name_of(code)
    for _, l in ipairs(targets) do if l.code == code then return l.name end end
    for _, l in ipairs(spoken) do if l.code == code then return l.name end end
    return code
end

local function track_name(t)
    local parts = {}
    if t.lang then parts[#parts + 1] = t.lang:upper() end
    if t.title then parts[#parts + 1] = t.title end
    return #parts > 0 and table.concat(parts, ' · ') or (T.track .. ' ' .. t.id)
end

local function stepper(label, property, step, low, high, show)
    local function move(by)
        return function()
            local v = math.max(low, math.min(high, (mp.get_property_number(property) or 0) + by))
            mp.set_property_number(property, math.floor(v / step + 0.5) * step)
        end
    end
    return { label = label, value = show(mp.get_property_number(property) or 0), less = move(-step), more = move(step) }
end

local ACCURACY = { auto = 'automatic', high = 'high', fast = 'fast' }

local MENUS = {
    subtitles = function()
        local on = engine.phase ~= 'off' and engine.phase ~= 'embedded' and engine.target
        local items = { { label = T.off, checked = not on and engine.phase ~= 'embedded', run = function() say('target', 'off') end } }
        for _, t in ipairs(prop['track-list'] or {}) do
            if t.type == 'sub' and t.id ~= engine.track then
                items[#items + 1] = {
                    label = track_name(t), note = T.from_file, checked = engine.phase == 'embedded' and t.selected,
                    run = function() say('embedded', tostring(t.id)) end,
                }
            end
        end
        items[#items + 1] = { label = T.translate, value = on and name_of(engine.target) or '', to = 'targets', checked = on }
        local heard = engine.source and name_of(engine.source) or nil
        items[#items + 1] = { label = T.spoken, value = heard or '…', to = 'spoken' }
        if on then
            items[#items + 1] = { label = T.accuracy, value = T[ACCURACY[engine.accuracy]], to = 'accuracy' }
        end
        if on and engine.source then items[#items + 1] = { label = T.save, run = function() say('save') end } end
        return T.subtitles, items
    end,
    targets = function()
        local items = {}
        for _, l in ipairs(targets) do
            items[#items + 1] = { label = l.name, checked = l.code == engine.target, run = function() say('target', l.code) end }
        end
        return T.translate, items
    end,
    spoken = function()
        local items = { { label = T.auto, checked = engine.auto, run = function() say('source', 'auto') end } }
        for _, l in ipairs(spoken) do
            local is = l.code == engine.source
            items[#items + 1] = { label = l.name, checked = is and not engine.auto, note = is and engine.auto and T.detected or nil,
                run = function() say('source', l.code) end }
        end
        return T.spoken, items
    end,
    accuracy = function()
        local items = {}
        for _, id in ipairs({ 'auto', 'high', 'fast' }) do
            local is = id == engine.accuracy
            -- what it came to, once it is known
            local note = is and id == 'auto' and engine.precise ~= nil and (engine.precise and T.high or T.fast) or nil
            items[#items + 1] = { label = T[ACCURACY[id]], checked = is, note = note, run = function() say('accuracy', id) end }
        end
        return T.accuracy, items
    end,
    audio = function()
        local items = {}
        for _, t in ipairs(prop['track-list'] or {}) do
            if t.type == 'audio' then
                items[#items + 1] = { label = track_name(t), checked = t.selected, run = function() mp.set_property_number('aid', t.id) end }
            end
        end
        if #items == 0 then items[1] = { label = T.no_audio } end
        return T.audio, items
    end,
    settings = function()
        local seconds = function(v) return string.format('%+.1f s', v):gsub('^%+0%.0', '0.0') end
        return T.settings, {
            stepper(T.speed, 'speed', 0.25, 0.25, 4, function(v) return v == 1 and T.normal or string.format('%.2f×', v) end),
            stepper(T.size, 'sub-scale', 0.1, 0.4, 3, function(v) return string.format('%d%%', v * 100 + 0.5) end),
            stepper(T.position, 'sub-margin-y', 10, 0, 300, function(v) return string.format('%d', v) end),
            stepper(T.delay, 'sub-delay', 0.1, -60, 60, seconds),
            stepper(T.sync, 'audio-delay', 0.1, -10, 10, seconds),
            { label = T.open, run = function() say('open') end },
            { label = T.paste, run = function() mp.commandv('script-message-to', mp.get_script_name(), 'paste') end },
        }
    end,
}
local PARENT = { targets = 'subtitles', spoken = 'subtitles', accuracy = 'subtitles' }
local ROW, MENU_WIDTH = 38, 350

local function choose(item)
    if not item then return end
    if item.to then
        open_menu(item.to, menu and menu.centred)
    elseif item.run then
        item.run()
        close_menu()
    elseif item.more then
        item.more()
    end
    request()
end

-- Fonts of some scripts draw much smaller than the Latin ones at the same size.
local function glyph_size(label)
    local b = label:byte() or 0
    if b >= 216 and b <= 219 then return 30 end -- Arabic
    if label:find('^\224\164') then return 25 end -- Devanagari
    if b == 224 or b == 225 and label:byte(2) < 184 then return 21 end -- other Indic, Thai, Georgian…
    if b >= 227 and b <= 237 then return 21 end -- Chinese, Japanese, Korean
    return 16
end

local function visible_rows() return math.max(3, math.floor((H - BAR - 90) / ROW)) end

local function scroll(by)
    if not menu then return end
    local _, items = MENUS[menu.id]()
    menu.top = math.max(0, math.min(math.max(0, #items - visible_rows()), menu.top + by))
    request()
end

local function draw_menu()
    local title, items = MENUS[menu.id]()
    local rows = math.min(#items, visible_rows())
    menu.top = math.max(0, math.min(menu.top, #items - rows))
    local h = 46 + rows * ROW + 8
    local x1 = menu.centred and W / 2 + MENU_WIDTH / 2 or W - 20
    local x0 = x1 - MENU_WIDTH
    local y1 = menu.centred and math.min(H - 20, H / 2 + h / 2) or H - BAR - 4
    local y0 = y1 - h
    zone(x0, y0, x1, y1, { wheel = function(d) scroll(-d * 2) end })
    box(x0 - 1, y0 - 1, x1 + 1, y1 + 1, 15, LINE, 0.55)
    box(x0, y0, x1, y1, 14, PANEL, 0.97)

    local parent = PARENT[menu.id]
    if parent and not menu.root then
        local over = zone(x0, y0, x1, y0 + 44, { click = function() open_menu(parent, menu.centred) end })
        icon('less', x0 + 22, y0 + 24, 16, over and INK or DIM, 1)
    end
    text(title, x0 + (parent and not menu.root and 38 or 18), y0 + 24, 4, 15, DIM, 1, true)

    for i = 1, rows do
        local n = menu.top + i
        local item = items[n]
        local y = y0 + 42 + (i - 1) * ROW
        local mid = y + ROW / 2
        local active = item.run or item.to
        local over = zone(x0 + 6, y, x1 - 6, y + ROW, { click = active and function() choose(item) end or nil, wheel = function(d) scroll(-d * 2) end })
        if over and mouse.recent then menu.at = n end
        if menu.at == n and (active or item.more) then box(x0 + 6, y + 1, x1 - 6, y + ROW - 1, 8, 'FFFFFF', 0.08) end
        if item.checked then icon('check', x0 + 24, mid, 17, ACCENT, 1) end
        local right = x1 - 18
        if item.more then
            local lx, rx = right - 104, right - 8
            local lo = zone(lx - 15, y + 4, lx + 15, y + ROW - 4, { click = item.less })
            local ro = zone(rx - 15, y + 4, rx + 15, y + ROW - 4, { click = item.more })
            icon('minus', lx, mid, 15, lo and ACCENT or DIM, 1)
            icon('plus', rx, mid, 15, ro and ACCENT or DIM, 1)
            text(item.value, (lx + rx) / 2, mid, 5, 15, INK, 1)
            right = lx - 20
        elseif item.to then
            icon('more', right - 5, mid, 15, DIM, 1)
            right = right - 18
            local v = shorten(item.value, 15, 130)
            text(v, right, mid, 6, 15, DIM, 1)
            right = right - width(v, 15) - 10
        elseif item.note then
            text(item.note, right, mid, 6, 13, DIM, 1)
            right = right - width(item.note, 13) - 10
        end
        -- Fallback fonts for these scripts draw much smaller than Latin at the same size
        local size = glyph_size(item.label)
        text(shorten(item.label, size, right - x0 - 42), x0 + 42, mid, 4, size, active and INK or (item.more and INK or DIM), 1)
    end
    if #items > rows then
        local track = rows * ROW
        local size = math.max(24, track * rows / #items)
        local y = y0 + 42 + (track - size) * menu.top / (#items - rows)
        box(x1 - 5, y, x1 - 2, y + size, 1.5, 'FFFFFF', 0.25)
    end
end

local MENU_KEYS = {
    UP = function() local _, l = MENUS[menu.id](); menu.at = (menu.at - 2) % #l + 1 end,
    DOWN = function() local _, l = MENUS[menu.id](); menu.at = menu.at % #l + 1 end,
    ENTER = function() local _, l = MENUS[menu.id](); choose(l[menu.at]) end,
    LEFT = function()
        local _, l = MENUS[menu.id]()
        local item = l[menu.at]
        if item and item.less then item.less() elseif PARENT[menu.id] and not menu.root then open_menu(PARENT[menu.id], menu.centred) end
    end,
    RIGHT = function()
        local _, l = MENUS[menu.id]()
        local item = l[menu.at]
        if item and item.more then item.more() elseif item and item.to then choose(item) end
    end,
    ESC = function() close_menu() end,
}

function open_menu(id, centred, root)
    menu = { id = id, top = 0, at = 1, centred = centred, root = root }
    local _, items = MENUS[id]()
    for i, item in ipairs(items) do
        if item.checked then
            menu.at = i
            menu.top = math.max(0, i - math.floor(visible_rows() / 2))
        end
    end
    for key, run in pairs(MENU_KEYS) do
        mp.add_forced_key_binding(key, 'menu-' .. key, function()
            if not menu then return end
            mouse.recent = false
            run()
            if menu then
                local rows = visible_rows()
                if menu.at <= menu.top then menu.top = menu.at - 1 elseif menu.at > menu.top + rows then menu.top = menu.at - rows end
            end
            request()
        end, { repeatable = key ~= 'ENTER' and key ~= 'ESC' })
    end
    request()
end

function close_menu()
    menu = nil
    for key in pairs(MENU_KEYS) do mp.remove_key_binding('menu-' .. key) end
    request()
end

local function toggle_menu(id)
    if menu and (menu.id == id or PARENT[menu.id] == id) then close_menu() else open_menu(id, prop['idle-active']) end
end

-- ── Screens ─────────────────────────────────────────────────────────────────────────────────────────────────────────

local function button(name, x, y, run, o)
    o = o or {}
    local size = o.size or 22
    local over = zone(x - 19, y - 19, x + 19, y + 19, { click = run, wheel = o.wheel })
    if over then box(x - 18, y - 18, x + 18, y + 18, 10, 'FFFFFF', 0.10 * alpha) end
    icon(name, x, y, size, o.lit and ACCENT or INK, (over and 1 or 0.86) * alpha)
    return over
end

local function change_volume(by)
    mp.set_property_bool('mute', false)
    local v = math.max(0, math.min(130, (prop.volume or 100) + by))
    mp.set_property_number('volume', v)
    return v
end

local function draw_controls()
    -- Shade under the controls and the title, so they read over any picture
    for i = 0, 23 do
        local h = (BAR + 50) / 24
        box(0, H - (i + 1) * h, W, H - i * h + 0.5, 0, '000000', 0.72 * (1 - i / 24) ^ 1.6 * alpha)
        if i < 14 then box(0, i * 6, W, (i + 1) * 6 + 0.5, 0, '000000', 0.5 * (1 - i / 14) ^ 1.6 * alpha) end
    end
    text(shorten(prop['media-title'] or '', 17, W * 0.6), 24, 30, 4, 17, INK, 0.92 * alpha)

    local duration, pos = prop.duration or 0, prop['time-pos'] or 0
    local x0, x1, y = 24, W - 24, H - 66
    local over = zone(x0 - 8, y - 14, x1 + 8, y + 12, {
        drag = function(x, done)
            if duration <= 0 then return end
            local t = math.max(0, math.min(1, (x - x0) / (x1 - x0))) * duration
            pos = t
            mp.commandv('seek', t, done and 'absolute+exact' or 'absolute+keyframes')
        end,
    }) or (held and held.drag and held.seek)
    if zones[#zones] then zones[#zones].seek = true end
    local r = over and 3 or 2
    local at = function(t) return duration > 0 and x0 + (x1 - x0) * math.max(0, math.min(1, t / duration)) or x0 end
    box(x0, y - r, x1, y + r, r, 'FFFFFF', 0.20 * alpha)
    if prop['demuxer-cache-time'] then box(x0, y - r, at(prop['demuxer-cache-time']), y + r, r, 'FFFFFF', 0.20 * alpha) end
    box(x0, y - r, math.max(at(pos), x0 + r), y + r, r, ACCENT, alpha)
    -- How far the subtitles are written
    if engine.target and engine.ready and (engine.phase == 'work' or engine.phase == 'done') then
        local till = engine.ready < 0 and x1 or at(engine.ready)
        box(x0, y + r + 3, till, y + r + 4.5, 0.7, ACCENT, 0.55 * alpha)
    end
    for _, c in ipairs(prop['chapter-list'] or {}) do
        if c.time > 0 then box(at(c.time) - 1, y - r, at(c.time) + 1, y + r, 0, '000000', 0.7 * alpha) end
    end
    if over then
        local x = math.max(x0, math.min(x1, mouse.x))
        box(at(pos) - 7, y - 7, at(pos) + 7, y + 7, 7, INK, alpha)
        local t = duration * (x - x0) / (x1 - x0)
        local label = clock(t)
        for _, c in ipairs(prop['chapter-list'] or {}) do
            if c.time <= t and c.title and c.title ~= '' then label = clock(t) .. '  ' .. c.title end
        end
        label = shorten(label, 14, 260)
        local w = width(label, 14) / 2 + 10
        local cx = math.max(w + 8, math.min(W - w - 8, x))
        box(cx - w, y - 42, cx + w, y - 17, 7, PANEL, 0.95 * alpha)
        text(label, cx, y - 29.5, 5, 14, INK, alpha)
    end

    local row = H - 30
    local wheel = function(d) change_volume(d * 2) end
    button(prop.pause and 'play' or 'pause', 40, row, function() mp.command('cycle pause') end, { size = 24 })
    button('back', 82, row, function() mp.command('seek -10 relative+exact') end)
    button('forward', 122, row, function() mp.command('seek 10 relative+exact') end)
    local v = prop.mute and 0 or prop.volume or 100
    button(v == 0 and 'mute' or v < 50 and 'quiet' or 'volume', 164, row, function() mp.command('cycle mute') end, { wheel = wheel })
    local vx0, vx1 = 190, 262
    zone(vx0 - 6, row - 14, vx1 + 6, row + 14, {
        wheel = wheel,
        drag = function(x)
            mp.set_property_bool('mute', false)
            mp.set_property_number('volume', math.floor(math.max(0, math.min(1, (x - vx0) / (vx1 - vx0))) * 100 + 0.5))
        end,
    })
    local vx = vx0 + (vx1 - vx0) * math.min(1, v / 100)
    box(vx0, row - 1.5, vx1, row + 1.5, 1.5, 'FFFFFF', 0.22 * alpha)
    box(vx0, row - 1.5, vx, row + 1.5, 1.5, INK, 0.9 * alpha)
    box(vx - 5, row - 5, vx + 5, row + 5, 5, INK, alpha)
    text(clock(pos) .. (duration > 0 and '  /  ' .. clock(duration) or ''), 284, row, 4, 15, INK, 0.86 * alpha)

    button(prop.fullscreen and 'window' or 'fullscreen', W - 40, row, function() mp.command('cycle fullscreen') end)
    button('settings', W - 82, row, function() toggle_menu('settings') end)
    button('audio', W - 124, row, function() toggle_menu('audio') end)
    local ours = engine.target and engine.phase ~= 'off' and engine.phase ~= 'embedded'
    button('subtitles', W - 166, row, function() toggle_menu('subtitles') end, { lit = ours or engine.phase == 'embedded' })
    if ours and W > 760 then
        local from = engine.source and engine.source:upper() or '···'
        local label = engine.as_spoken and from or from .. ' → ' .. engine.target:upper()
        local w = width(label, 13, true)
        zone(W - 200 - w, row - 14, W - 186, row + 14, { click = function() toggle_menu('subtitles') end })
        text(label, W - 194, row, 6, 13, INK, 0.7 * alpha, true)
    end
end

-- What the subtitles are up to, while there is something to wait for
local function draw_status()
    local label
    if opening then
        label = T.opening
    elseif engine.phase == 'download' then
        label = string.format('%s  %d%%', T.download, engine.download or 0)
        if (engine.size or 0) >= 200 then label = string.format('%s · %d MB', label, engine.size) end
    elseif engine.phase == 'detect' then
        label = T.detect
    elseif engine.holding then
        label = T.work
    else
        return
    end
    local hint = not opening and engine.holding and T.play_now or nil
    local w = 38 + width(label, 15) + (hint and width(hint, 13) + 22 or 0) + 16
    local x1, y0 = W - 24, 22
    local x0 = x1 - w
    box(x0, y0, x1, y0 + 36, 18, PANEL, 0.94)
    if not opening and engine.phase == 'download' then
        box(x0 + 18, y0 + 31, x1 - 18, y0 + 32.5, 0.7, 'FFFFFF', 0.12)
        box(x0 + 18, y0 + 31, x0 + 18 + (w - 36) * (engine.download or 0) / 100, y0 + 32.5, 0.7, ACCENT, 1)
    end
    local pulse = 0.55 + 0.45 * math.sin(mp.get_time() * 4)
    box(x0 + 17, y0 + 14, x0 + 25, y0 + 22, 4, ACCENT, pulse)
    text(label, x0 + 36, y0 + 18, 4, 15, INK, 1)
    if hint then text(hint, x1 - 16, y0 + 18, 6, 13, DIM, 1) end
end

local function draw_toast()
    if not toast then return end
    local left = toast.till - mp.get_time()
    if left <= 0 then toast = nil return end
    local a = math.min(1, left / 0.2)
    local label = shorten(toast.text, 16, W - 120)
    local w = math.max(width(label, 16) + 40, toast.bar and 180 or 0)
    local h = toast.bar and 48 or 38
    local y0 = 70
    box(W / 2 - w / 2, y0, W / 2 + w / 2, y0 + h, toast.bar and 14 or 19, PANEL, 0.94 * a)
    text(label, W / 2, y0 + 19, 5, 16, INK, a)
    if toast.bar then
        local bx0, bx1 = W / 2 - w / 2 + 18, W / 2 + w / 2 - 18
        box(bx0, y0 + 34, bx1, y0 + 37, 1.5, 'FFFFFF', 0.18 * a)
        box(bx0, y0 + 34, bx0 + (bx1 - bx0) * math.min(1, toast.bar), y0 + 37, 1.5, ACCENT, a)
    end
end

local function draw_logo(cx, cy, k)
    local p = function(path, c, a) shape('m 0 0 m 100 100 ' .. path, c, a, cx - 50 * k, cy - 50 * k, k) end
    p('m 38 17 l 74 38 l 38 59', INK, 1)
    p(rrect(14, 70, 60, 77, 3.5) .. ' ' .. rrect(66, 70, 86, 77, 3.5), INK, 0.35)
    p(rrect(26, 84, 74, 91, 3.5), ACCENT, 1)
end

local function draw_idle()
    local cx, cy = W / 2, H / 2 - 20
    if not menu then
        draw_logo(cx, cy - 104, 0.92)
        text(T.drop, cx, cy, 5, 28, INK, 1, true)
        text(T.hint, cx, cy + 32, 5, 16, DIM, 1)
        local y, gap = cy + 66, 12
        local choices = {
            { T.open, 'Ctrl O', function() say('open') end },
            { T.paste, 'Ctrl V', function() mp.commandv('script-message-to', mp.get_script_name(), 'paste') end },
        }
        local total = -gap
        for _, c in ipairs(choices) do
            c.w = width(c[1], 16) + width(c[2], 13) + 56
            total = total + c.w + gap
        end
        local x = cx - total / 2
        for _, c in ipairs(choices) do
            local over = zone(x, y, x + c.w, y + 42, { click = c[3] })
            box(x, y, x + c.w, y + 42, 11, 'FFFFFF', over and 0.14 or 0.08)
            text(c[1], x + 18, y + 21, 4, 16, INK, 1)
            text(c[2], x + c.w - 18, y + 21, 6, 13, DIM, 1)
            x = x + c.w + gap
        end
    end
    local lang = engine.target and name_of(engine.target) or T.off
    local label = T.subtitles_in .. '  '
    local a, b = width(label, 15), width(lang, 15, true)
    local x0 = cx - (a + b + 22) / 2
    local over = zone(x0 - 14, H - 62, x0 + a + b + 36, H - 28, { click = function() if menu then close_menu() else open_menu('targets', true, true) end end })
    if over then box(x0 - 14, H - 62, x0 + a + b + 36, H - 28, 10, 'FFFFFF', 0.07) end
    text(label, x0, H - 45, 4, 15, DIM, 1)
    text(lang, x0 + a + 4, H - 45, 4, 15, ACCENT, 1, true)
    icon('more', x0 + a + b + 18, H - 45, 14, DIM, 1)
end

-- ── Showing and hiding ──────────────────────────────────────────────────────────────────────────────────────────────

local function wanted()
    if prop['idle-active'] then return false end
    if menu or held then return true end
    local still = mp.get_time() - mouse.moved > HIDE
    if mouse.inside and mouse.y > H - BAR and mouse.y < H - 2 and not still then return true end
    return not still or (prop.pause and not engine.holding)
end

local function area(name, x0, y0, x1, y1)
    mp.set_mouse_area(x0 * S, y0 * S, x1 * S, y1 * S, name)
end

-- Subtitles step up while the controls are there
local function raise(up)
    if up == raised then return end
    raised = up
    mp.set_property_number('sub-pos', up and math.max(50, math.floor(100 - (BAR - 22) / H * 100)) or 100)
end

local function draw()
    local w, h = mp.get_osd_size()
    if not w or w == 0 or h == 0 then return end
    S = math.max(prop['display-hidpi-scale'] or 1, h / 1080, 0.5)
    if w / S < 640 then S = w / 640 end -- a small window shrinks the controls instead of losing some
    W, H = w / S, h / S
    out, zones = {}, {}
    if prop['idle-active'] then
        draw_idle()
    else
        if alpha > 0.01 then draw_controls() end
        draw_status()
    end
    if menu then draw_menu() end
    draw_toast()
    overlay.res_x, overlay.res_y = W, H
    overlay.data = table.concat(out, '\n')
    overlay:update()
    raise(alpha > 0.5)

    -- mpv drags the window from anywhere the interface does not claim
    if prop['idle-active'] or menu then
        area('legendar-controls', 0, 0, W, H)
    elseif alpha > 0.5 then
        area('legendar-controls', 0, H - BAR, W, H)
    else
        area('legendar-controls', 0, 0, 0, 0)
    end
end

local timer
local last = 0
local function tick()
    local now = mp.get_time()
    local goal = wanted() and 1 or 0
    local moving = alpha ~= goal
    if moving then
        local step = math.min(0.05, now - last) / 0.14
        alpha = goal > alpha and math.min(1, alpha + step) or math.max(0, alpha - step)
    end
    last = now
    draw()
    local busy = moving or toast or opening or engine.phase == 'download' or engine.phase == 'detect' or engine.holding
    -- One more look when the mouse has been still for long enough
    local wait = busy and 1 / 40 or alpha > 0 and 0.25 or nil
    timer = wait and mp.add_timeout(wait, function() timer = nil; tick() end) or nil
end

function request()
    if timer then
        if (timer.timeout or 0) <= 1 / 40 then return end
        timer:kill()
    end
    timer = mp.add_timeout(0.01, function() timer = nil; tick() end)
end

-- ── Mouse ───────────────────────────────────────────────────────────────────────────────────────────────────────────

local function hit(what)
    for i = #zones, 1, -1 do
        local z = zones[i]
        if mouse.x >= z.x0 and mouse.x < z.x1 and mouse.y >= z.y0 and mouse.y < z.y1 and (not what or z[what]) then return z end
    end
end

mp.observe_property('mouse-pos', 'native', function(_, m)
    if not m then return end
    local x, y = m.x / S, m.y / S
    if x ~= mouse.x or y ~= mouse.y then
        mouse.x, mouse.y, mouse.moved, mouse.recent = x, y, mp.get_time(), true
        if held and held.drag then held.drag(x, false) end
    end
    if mouse.inside and not m.hover then mouse.moved = 0 end
    mouse.inside = m.hover
    request()
end)

local function press()
    local z = hit()
    if menu and not hit('wheel') and not (z and z.click) then
        close_menu()
        return
    end
    z = z and (z.click or z.drag) and z or hit('click')
    held = z
    if z and z.drag then z.drag(mouse.x, false) end
end

local function release()
    local z = held
    held = nil
    if not z then return end
    if z.drag then
        z.drag(mouse.x, true)
    elseif mouse.x >= z.x0 and mouse.x < z.x1 and mouse.y >= z.y0 and mouse.y < z.y1 then
        z.click()
    end
    request()
end

local function wheel(d)
    return function()
        local z = hit('wheel')
        if z then z.wheel(d) elseif not menu then mp.commandv('script-message-to', mp.get_script_name(), 'volume', d * 2) end
    end
end

-- Playlists are all called "master.m3u8": the folder says more.
mp.register_event('start-file', function()
    opening = mp.get_property('path', ''):find('^%a[%w+.-]*://') ~= nil
    request()
end)
mp.register_event('file-loaded', function()
    opening = false
    local url, name = mp.get_property('path', ''), mp.get_property('media-title', '')
    if not url:find('^https?://') or not (name:find('^%.') or name:lower():find('^[%w_-]*%.m3u8') or name:lower():find('^[%w_-]*%.mpd')) then return end
    local host, path = url:match('^https?://([^/?#]+)([^?#]*)')
    local best = host
    for part in (path or ''):gmatch('[^/]+') do
        if not part:lower():find('%.m3u8$') and not part:lower():find('%.mpd$') then best = part:gsub('%.%w+$', '') end
    end
    if best then mp.set_property('file-local-options/force-media-title', best) end
end)

mp.set_key_bindings({
    { 'mbtn_left', release, press }, { 'mbtn_left_dbl', 'ignore' }, { 'wheel_up', wheel(1) }, { 'wheel_down', wheel(-1) },
}, 'legendar-controls', 'force')

-- One click on the video pauses, two go full screen, and a drag moves the window
local click, down
mp.set_key_bindings({
    {
        'mbtn_left',
        function()
            if not down or math.abs(down.x - mouse.x) + math.abs(down.y - mouse.y) > 6 then return end
            if click then click:kill() end
            click = mp.add_timeout(0.22, function() click = nil; mp.command('cycle pause') end)
        end,
        function() down = { x = mouse.x, y = mouse.y } end,
    },
    { 'mbtn_left_dbl', function()
        if click then click:kill(); click = nil end
        down = nil
        mp.command('cycle fullscreen')
    end },
}, 'legendar-video', 'force')
mp.enable_key_bindings('legendar-video', 'allow-vo-dragging+allow-hide-cursor')
mp.enable_key_bindings('legendar-controls') -- last, so it wins where both apply

-- ── What comes from outside ─────────────────────────────────────────────────────────────────────────────────────────

for name, kind in pairs({
    pause = 'bool', duration = 'number', ['time-pos'] = 'number', volume = 'number', mute = 'bool', fullscreen = 'bool',
    ['media-title'] = 'string', ['track-list'] = 'native', ['chapter-list'] = 'native', ['demuxer-cache-time'] = 'number',
    ['idle-active'] = 'bool', ['display-hidpi-scale'] = 'number', ['osd-dimensions'] = 'native', speed = 'number', ['sub-scale'] = 'number',
}) do
    mp.observe_property(name, kind, function(_, v)
        prop[name] = v
        -- While hidden, the clock running is no reason to draw
        if (name ~= 'time-pos' and name ~= 'demuxer-cache-time') or alpha > 0 then request() end
    end)
end

local on = mp.register_script_message

-- Scripts most systems draw with a fallback font, which comes out small next to Latin
local SMALL = { ar = true, fa = true, ur = true, hi = true, bn = true, ta = true, th = true }
local sub_size = mp.get_property_number('sub-font-size')

on('state', function(json)
    local before = engine
    engine = utils.parse_json(json) or engine
    if engine.phase ~= before.phase then
        if engine.phase == 'silent' then announce(T.silent, 3) end
        if engine.phase == 'error' then announce(string.format(T.failed, engine.error), 9) end
    end
    if engine.as_spoken and not before.as_spoken and engine.target:sub(1, 2) ~= engine.source:sub(1, 2) then
        announce(string.format(T.original, engine.source_name or engine.source), 5)
    end
    local shows = engine.phase ~= 'embedded' and (engine.as_spoken and engine.source or engine.target)
    mp.set_property_number('sub-font-size', sub_size * (SMALL[shows] and 1.35 or 1))
    request()
end)
on('languages', function(json)
    local l = utils.parse_json(json) or {}
    targets, spoken = l.targets or {}, l.spoken or {}
    request()
end)
on('saved', function(json)
    local r = utils.parse_json(json) or {}
    announce(r.path and string.format(T.saved, r.path) or T[r.error] or r.error or '?', 4)
end)

on('menu', function(id) if MENUS[id] then toggle_menu(id) end end)
on('escape', function() if prop.fullscreen then mp.set_property_bool('fullscreen', false) end end)
on('seek', function(by)
    if prop['idle-active'] then return end
    mp.commandv('seek', by, 'relative+exact')
    mouse.moved = mp.get_time() - HIDE + 1.2 -- a glimpse of where we are
    request()
end)
on('volume', function(by)
    local v = change_volume(tonumber(by))
    announce(string.format('%s  %d%%', T.volume, v), 1, v / 100)
end)
on('mute', function()
    mp.command('cycle mute')
    announce(mp.get_property_bool('mute') and T.muted or string.format('%s  %d%%', T.volume, prop.volume or 100), 1)
end)
on('speed', function(by)
    by = tonumber(by)
    local v = by == 0 and 1 or math.max(0.25, math.min(4, mp.get_property_number('speed') + by))
    mp.set_property_number('speed', v)
    announce(string.format('%s  %.2f×', T.speed, v))
end)
on('sub-delay', function(by)
    mp.commandv('add', 'sub-delay', by)
    announce(string.format('%s  %+.1f s', T.delay, mp.get_property_number('sub-delay')))
end)
on('sub-scale', function(by)
    local v = math.max(0.4, math.min(3, mp.get_property_number('sub-scale') + tonumber(by)))
    mp.set_property_number('sub-scale', v)
    announce(string.format('%s  %d%%', T.size, v * 100 + 0.5))
end)
on('screenshot', function() mp.command('no-osd screenshot subtitles'); announce(T.shot) end)

local before_off
on('toggle-subtitles', function()
    if engine.phase == 'off' or not engine.target then
        say('target', before_off or 'en')
    else
        before_off = engine.target
        say('target', 'off')
    end
end)

local function clipboard()
    local s = mp.get_property('clipboard/text')
    if s and s ~= '' then return s end
    for _, args in ipairs({ { 'wl-paste', '-n' }, { 'xclip', '-o', '-selection', 'clipboard' } }) do
        local r = mp.command_native({ name = 'subprocess', args = args, capture_stdout = true, playback_only = false })
        if r and r.status == 0 then return r.stdout end
    end
end
on('paste', function()
    local s = (clipboard() or ''):gsub('^%s+', ''):gsub('%s+$', '')
    if s:match('^%a[%w+.-]*://%S+$') or ((s:sub(1, 1) == '/' or s:match('^%a:[\\/]')) and utils.file_info(s)) then
        mp.commandv('loadfile', s)
        mp.set_property_bool('pause', false)
    else
        announce(T.no_link, 2.5)
    end
end)

mp.register_event('end-file', function(e)
    if e.reason == 'error' then announce(opening and T.cannot_open_link or T.cannot_open, opening and 8 or 5) end
    opening = false
end)

mp.set_property('background-color', '#0E0E10') -- not in mpv.conf: versions before 0.38 would refuse to start
say('hello')
request()
