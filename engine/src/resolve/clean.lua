-- 用意した場所を片付ける。中に人が何かを入れていたら、触らない。
local home = pj and bin(A.place)
if home and #(home:GetClipList() or {}) == 0 and #(home:GetSubFolderList() or {}) == 0 then
  local pool = pj:GetMediaPool()
  local now = pool:GetCurrentFolder()
  if now and now:GetUniqueId() == A.place then pool:SetCurrentFolder(pool:GetRootFolder()) end
  out("done", pool:DeleteFolders({ home }))
end
