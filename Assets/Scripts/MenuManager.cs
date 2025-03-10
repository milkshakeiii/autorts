using BrainCloud;
using TMPro;
using System.Collections.Generic;
using UnityEngine;
using Steamworks;

public class MenuManager : MonoBehaviour
{
    public TMP_Text ratingText;
    public GameObject enableAfterRatingRetrieved;

    private int rating;

    // Start is called once before the first execution of Update after the MonoBehaviour is created
    void Start()
    {
        GetCurrentMMR();
    }

    private void GetCurrentMMR()
    {
        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
            Dictionary<string, object> jsonMessage = (Dictionary<string, object>)BrainCloud.JsonFx.Json.JsonReader.Deserialize(response);
            Dictionary<string, object> jsonData = (Dictionary<string, object>)jsonMessage["data"];
            Dictionary<string, object> stats = (Dictionary<string, object>)jsonData["statistics"];
            rating = (int)stats["mmr"];
            ratingText.text = "Your rating: " + rating.ToString();
            enableAfterRatingRetrieved.SetActive(true);
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.PlayerStatisticsService.ReadAllUserStats(successCallback, failureCallback);
    }

    // Update is called once per frame
    void Update()
    {
        
    }


    private readonly string LobbyStrategy = "strategy";
    private readonly string StrategyAbsolute = "absolute";
    private readonly string StrategyCompound = "compound";
    private readonly string LobbyAlignment = "alignment";
    private readonly string UserItemsServiceCriteria = "criteria";
    private readonly string CriteriaPing = "ping";
    private readonly string StrategyRangedPercent = "ranged-percent";
    private readonly string AlignmentCenter = "center";
    private readonly string CriteraRating = "rating";
    private readonly string CompoundAlgos = "algos";
    private readonly string CompoundRanges = "compound-ranges";
    private Dictionary<string, object> MatchmakingAlgo()
    {
        Dictionary<string, object> algo = new ();

        algo[LobbyStrategy] = StrategyCompound;

        // make algos
        List<Dictionary<string, string>> algos = new List<Dictionary<string, string>>();
        Dictionary<string, string> pingAlgo = new Dictionary<string, string>();
        Dictionary<string, string> ratingAlgo = new Dictionary<string, string>();
        pingAlgo[LobbyStrategy] = StrategyAbsolute;
        pingAlgo[LobbyAlignment] = StrategyAbsolute;
        pingAlgo[UserItemsServiceCriteria] = CriteriaPing;

        ratingAlgo[LobbyStrategy] = StrategyRangedPercent;
        ratingAlgo[LobbyAlignment] = AlignmentCenter;
        ratingAlgo[UserItemsServiceCriteria] = CriteraRating;

        algos.Add(pingAlgo);
        algos.Add(ratingAlgo);
        algo[CompoundAlgos] = algos.ToArray();

        Dictionary<int, float[]> compoundRange = new Dictionary<int, float[]>();
        float[] ratingRadius = { 250f, 400.0f, 2000f };
        compoundRange[2000] = ratingRadius; // key is ping ms
        var compoundedRangeData = new List<object[]>();
        foreach (var item in compoundRange)
        {
            object[] newData = { item.Key, item.Value };
            compoundedRangeData.Add(newData);
        }
        algo[CompoundRanges] = compoundedRangeData.ToArray();

        return algo;
    }

    public void FindGame()
    {
        string lobbyType = "1v1";
        int maxSteps = 3;
        string[] otherUserCxIds = { };

        Dictionary<string, object> algo = MatchmakingAlgo();

        SuccessCallback successCallback = (response, cbObject) =>
        {
            Debug.Log(string.Format("Success | {0}", response));
        };
        FailureCallback failureCallback = (status, code, error, cbObject) =>
        {
            Debug.Log(string.Format("Failed | {0}  {1}  {2}", status, code, error));
        };

        NetworkSetup._bc.LobbyService.FindOrCreateLobby(
            lobbyType,
            rating,
            maxSteps,
            algo,
            new Dictionary<string, object>(),
            true,
            new Dictionary<string, object>(),
            null,
            new Dictionary<string, object>(),
            otherUserCxIds,
            successCallback,
            failureCallback,
            null
        );
    }
}
