-- matchback が DaVinci Resolve と話すときの共通部分。1行に1つ、「@@名前<TAB>値…」の形で返す。
local function out(k, ...)
  local t = {}
  for i = 1, select("#", ...) do t[i] = tostring((select(i, ...))):gsub("[\t\r\n]", " ") end
  print("@@" .. k .. "\t" .. table.concat(t, "\t"))
end
local r = Resolve and Resolve()
if not r then out("closed") return end
local pm = r:GetProjectManager()
local pj = pm and pm:GetCurrentProject()

-- none=無い empty=作りたての無題 unsaved=保存していない無題 named=名前がある
-- 一覧（GetProjectListInCurrentFolder）は、起動の途中に呼ぶとDaVinciが落ちる。無題に手を付けた後だけ使う
local function kind()
  if not pj then return "none" end
  local n = pj:GetName()
  if n == "Untitled Project" then
    -- 手を付けた無題は、DaVinciが名前に日付を付ける。中身があってこの名前なら、この名前で保存した物
    local root = pj:GetMediaPool():GetRootFolder()
    local used = pj:GetTimelineCount() > 0 or #(root:GetClipList() or {}) > 0 or #(root:GetSubFolderList() or {}) > 0
    return used and "named" or "empty"
  end
  if n:find("^Untitled Project %d%d%d%d%-%d%d%-%d%d_%d+$") then
    for _, x in ipairs(pm:GetProjectListInCurrentFolder() or {}) do if x == n then return "named" end end
    return "unsaved"
  end
  return "named"
end
local function bin(id)
  for _, f in ipairs(pj:GetMediaPool():GetRootFolder():GetSubFolderList() or {}) do if f:GetUniqueId() == id then return f end end
end
-- 使われていない名前にする（同じ名前のタイムラインを読み込ませると、DaVinciはそのあと保存できなくなる）
local function free(base, used)
  local n, i = base, 1
  while used[n:lower()] do i = i + 1; n = base .. " " .. i end
  return n
end
