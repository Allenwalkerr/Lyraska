// Deponun hesap adı. Ad iki kez değişti (gozlemesevdalisi → lahmacunveayran → Allenwalkerr) ve eski
// adresler yönlendirmiyor; check:docs eski adlara giden linki reddeder.
export const CURRENT_OWNER = "Allenwalkerr";
const OLD_OWNER = /github\.com\/(?:gozlemesevdalisi|lahmacunveayran)\//i;

/** Metindeki ilk eski hesap adına giden link parçası; yoksa null. */
export function findOldOwnerLink(text) {
  return OLD_OWNER.exec(text)?.[0] ?? null;
}
