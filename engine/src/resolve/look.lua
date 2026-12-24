out("product", r:GetProductName(), r:GetVersionString())
out("project", kind(), pj and pj:GetName() or "", pj and pj:GetSetting("timelineFrameRate") or "")
out("page", r:GetCurrentPage() or "")
out("rendering", pj and pj:IsRenderingInProgress() or false)
