-- 用意した場所に、タイムラインを読み込ませる。
if not pj then out("changed", "") return end
if pj:GetName() ~= A.expect then out("changed", pj:GetName()) return end
local pool = pj:GetMediaPool()
local home = bin(A.place)
if not home then out("lost") return end
for i = 1, pj:GetTimelineCount() do
  if pj:GetTimelineByIndex(i):GetName():lower() == A.name:lower() then out("lost") return end
end
local before = pool:GetCurrentFolder()
pool:SetCurrentFolder(home)
local tl = pool:ImportTimelineFromFile(A.file, { timelineName = A.name, importSourceClips = true, sourceClipsPath = A.root, setProjectSettings = A.new })
if not tl then
  if before then pool:SetCurrentFolder(before) end
  -- 読み込みが失敗しても、中身が残っているビンは消さない。
  if #(home:GetClipList() or {}) == 0 and #(home:GetSubFolderList() or {}) == 0 then pool:DeleteFolders({ home }) end
  out("failed") return
end
if not A.tracks then
  for _, c in ipairs(home:GetClipList() or {}) do
    if c:GetClipProperty("File Path") == "" and c:GetName() ~= A.name then pcall(function() c:SetName(A.multicam) end) end
  end
end
pj:SetCurrentTimeline(tl)
r:OpenPage("edit")
tl:SetCurrentTimecode(tl:GetStartTimecode())
out("timeline", tl:GetName(), tl:GetEndFrame() - tl:GetStartFrame(), #(tl:GetItemListInTrack("video", 1) or {}), tl:GetSetting("timelineFrameRate"))
if A.new then out("saved", pm:SaveProject()) end
-- 新しく読み込んだタイムラインだけを見る。取得できなくても読み込みの成功を取り消さない。
local ok, count = pcall(function()
  local n = 0
  for i = 1, tl:GetTrackCount("audio") do
    if #(tl:GetItemListInTrack("audio", i) or {}) > 0 then n = n + 1 end
  end
  return n
end)
if ok then out("audio_tracks", count) end
out("done", pj:GetName())
