-- 送り先を用意して、使う素材の頭のタイムコードをDaVinciに聞く。
if pj and pj:IsRenderingInProgress() then out("busy", "rendering") return end
local made = false
if A.new then
  local k = kind()
  if k == "unsaved" then out("unsaved", pj:GetName()) return end
  if k == "named" then
    -- 編集中のプロジェクトを保存してから切り替える
    local saved = pm:SaveProject()
    if saved == nil then out("busy", "window") return end
    if not saved then out("cannot_save", pj:GetName()) return end
  end
  -- 起動中のプロジェクト一覧の取得は危険。同じ収録を再送しても既存名を試さずに済むよう日時を付ける。
  local base = A.project .. os.date(" %Y%m%d-%H%M%S")
  pj = nil
  for i = 1, 3 do
    pj = pm:CreateProject(i == 1 and base or base .. " " .. i)
    if pj then break end
  end
  if not pj then out("busy", "window") return end
  made = true
elseif kind() == "none" or kind() == "empty" then
  out("no_project") return
elseif A.expect ~= "" and pj:GetName() ~= A.expect then
  out("changed", pj:GetName()) return
end
local pool = pj:GetMediaPool()
local root, before = pool:GetRootFolder(), pool:GetCurrentFolder()
local used = {}
for i = 1, pj:GetTimelineCount() do used[pj:GetTimelineByIndex(i):GetName():lower()] = true end
for _, f in ipairs(root:GetSubFolderList() or {}) do used[f:GetName():lower()] = true end
local name = free(A.name, used)
local home = pool:AddSubFolder(root, name)
if not home then out("busy", "window") return end
out("project", kind(), pj:GetName(), made)
out("place", home:GetUniqueId(), name)
pool:SetCurrentFolder(home)
-- 送信全体の残り時間は分からない。素材確認の本数だけをその都度知らせる。
out("checking", 0)
pcall(io.flush)
for i, f in ipairs(A.files) do
  local halt = io.open(A.stop)
  if halt then
    halt:close()
    if before then pool:SetCurrentFolder(before) end
    pool:DeleteFolders({ home })
    out("stopped") return
  end
  local got = pool:ImportMedia({ f })
  local c = got and got[1]
  if c then out("clip", i, c:GetClipProperty("Start TC"), c:GetClipProperty("Drop frame"), c:GetClipProperty("FPS"), c:GetClipProperty("Frames")) else out("clip", i) end
  pcall(io.flush)
end
-- 聞くために入れた物は片付ける（タイムラインの読み込みで、改めて正しく入る）
local mine = home:GetClipList() or {}
if #mine > 0 then pool:DeleteClips(mine) end
if before then pool:SetCurrentFolder(before) end
out("ready", #(home:GetClipList() or {}))
