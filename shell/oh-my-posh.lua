-- Oh My Posh in cmd, through Clink.
local themes = os.getenv("POSH_THEMES_PATH")
if themes then
    load(io.popen('oh-my-posh init cmd --config "' .. themes .. '\\atomic.omp.json"'):read("*a"))()
end
